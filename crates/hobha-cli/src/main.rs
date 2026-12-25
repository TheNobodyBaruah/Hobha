//! Terminal client for development. Runs a conversation described in a TOML file.

mod plan;
mod screen;

use std::env;
use std::io::{BufRead, stdin};
use std::process::ExitCode;
use std::sync::Arc;
use std::{fs, thread};

use hobha_domain::{SessionId, SessionStatus, UNFINISHED, one_line};
use hobha_orchestrator::{Conversation, Live, Refused, SystemClock, create, recover};
use hobha_store::{EventStore, PgStore};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use uuid::Uuid;

use plan::Plan;
use screen::{HELP, Screen, Typed, is_last, status};

const USAGE: &str = "\
Use it like this:
  cargo run -p hobha-cli -- run FILE         start the conversation in this file
  cargo run -p hobha-cli -- resume ID FILE   continue one that was paused or interrupted
  cargo run -p hobha-cli -- name NAME        what the agents call you, from the next conversation on";

/// The database in compose.yaml. Its password is no secret: it only listens on this computer.
const DEVELOPMENT_DATABASE: &str = "postgres://postgres:hobha@127.0.0.1:54329/hobha";

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        ["run", file] => run(file).await,
        ["resume", id, file] => resume(id, file).await,
        ["name", name] => set_name(name).await,
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// An empty name goes back to "the user".
async fn set_name(name: &str) -> Result<(), String> {
    let name = one_line(name);
    let store = open_store().await?;
    let mut settings = store.app_settings().await.map_err(text)?;
    settings.user_name = (!name.is_empty()).then_some(name);
    store.save_app_settings(&settings).await.map_err(text)?;
    match settings.user_name {
        Some(name) => println!("Saved. In new conversations the agents call you {name}."),
        None => println!("Saved. In new conversations the agents call you \"the user\"."),
    }
    store.close().await;
    Ok(())
}

async fn run(file: &str) -> Result<(), String> {
    let plan = read_plan(file)?;
    let mut new = plan.new_session();
    let providers = plan.providers(&new)?; // before saving anything, in case a key is missing
    let store = open_store().await?;
    if new.user_name.is_none() {
        new.user_name = store.app_settings().await.map_err(text)?.user_name;
    }

    // Another window may be running it right now, so it is not touched here.
    if let Some(other) = store.with_status(&UNFINISHED).await.map_err(text)?.first() {
        return Err(format!(
            "Another conversation is running. If it is in another window, stop it there first.\n\
             If it was interrupted, continue it with the file it began with:\n  \
             cargo run -p hobha-cli -- resume {} FILE",
            other.0
        ));
    }
    create(&*store, &new).await.map_err(text)?;
    let clock = Arc::new(SystemClock);
    let talk = Conversation::open(store.clone(), clock, Arc::new(providers), new.id)
        .await
        .map_err(text)?;
    println!("Topic: {}\n{HELP}\n", new.topic);
    talk_in_terminal(&store, talk, new.id, file, false).await
}

async fn resume(id: &str, file: &str) -> Result<(), String> {
    let id = Uuid::parse_str(id).map_err(|_| "That ID is not complete.".to_owned())?;
    let id = SessionId(id);
    let plan = read_plan(file)?;
    let store = open_store().await?;
    let clock = Arc::new(SystemClock);
    let setup = store.setup(id).await.map_err(text)?;
    let providers = plan.providers(&setup)?;
    recover(store.clone(), clock.clone()).await.map_err(text)?;

    let screen = Screen::new(&setup);
    println!("Topic: {}\n{HELP}\n", setup.topic);
    for event in store.events(id).await.map_err(text)? {
        let is_message = matches!(
            event.payload,
            hobha_domain::EventPayload::MessageCommitted { .. }
        );
        if is_message && let Some(line) = screen.show(&Live::Event(event)) {
            println!("{line}");
        }
    }
    let talk = Conversation::open(store.clone(), clock, Arc::new(providers), id)
        .await
        .map_err(text)?;
    talk_in_terminal(&store, talk, id, file, true).await
}

/// Shows the conversation and passes on what the user types, until it ends or the user leaves.
async fn talk_in_terminal(
    store: &PgStore,
    talk: Conversation,
    id: SessionId,
    file: &str,
    was_paused: bool,
) -> Result<(), String> {
    let screen = Screen::new(&store.setup(id).await.map_err(text)?);
    println!("ID: {}", id.0);
    let mut live = talk.watch();
    if was_paused && store.session(id).await.map_err(text)?.status == SessionStatus::Paused {
        talk.resume().await.map_err(text)?;
    } else {
        talk.start().await.map_err(text)?;
    }

    let mut typed = read_lines();
    // `None` once the user has left. The conversation then pauses by itself, because nobody holds it
    // any more, and `live` closes when that has been saved.
    let mut talk = Some(talk);
    let mut was_waiting = false;
    loop {
        tokio::select! {
            news = live.recv() => match news {
                Ok(news) => {
                    // It is repeated while it lasts, but one line is enough.
                    let waiting = news == Live::WaitingForUser;
                    if !(waiting && was_waiting)
                        && let Some(line) = screen.show(&news)
                    {
                        println!("{line}");
                    }
                    was_waiting = waiting;
                    if is_last(&news) {
                        break;
                    }
                }
                Err(RecvError::Lagged(missed)) => println!("[{missed} updates were not shown]"),
                Err(RecvError::Closed) => break,
            },
            Some(line) = typed.recv() => {
                if let Some(talk) = &talk
                    && let Err(refused) = obey(talk, screen.read(&line)).await
                {
                    println!("[Not done: {refused}]");
                }
            }
            _ = tokio::signal::ctrl_c(), if talk.is_some() => {
                println!("\n[Leaving]");
                talk = None;
            }
        }
    }

    let session = store.session(id).await.map_err(text)?;
    println!("\nSaved. The conversation {}.", status(session.status));
    if session.status != SessionStatus::Ended {
        println!(
            "To continue it:\n  cargo run -p hobha-cli -- resume {} {file}",
            id.0
        );
    }
    store.close().await;
    Ok(())
}

async fn obey(talk: &Conversation, typed: Typed) -> Result<(), Refused> {
    match typed {
        Typed::Nothing => Ok(()),
        Typed::Say { text, to } => {
            talk.say(&text, to).await?;
            println!("[Received. It is added as soon as nobody is speaking]");
            Ok(())
        }
        Typed::Next(agent) => {
            talk.pick(agent).await?;
            println!("[Chosen]");
            Ok(())
        }
        Typed::Pause => {
            println!("[Pausing after this turn]");
            talk.pause().await
        }
        Typed::Resume => talk.resume().await,
        Typed::Stop => talk.stop().await,
        Typed::Help => {
            println!("{HELP}");
            Ok(())
        }
        Typed::Unknown => {
            println!("[Unknown command or name. /help shows what you can type]");
            Ok(())
        }
    }
}

/// Reads the keyboard in a thread of its own. Waiting for a key cannot be cancelled, so a Tokio task
/// would keep the program open at the end until Enter is pressed.
fn read_lines() -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel(16);
    thread::spawn(move || {
        let mut keyboard = stdin().lock();
        let mut line = Vec::new();
        // 0 bytes means that the input has ended. The conversation goes on without it.
        while keyboard.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&line).into_owned();
            if sender.blocking_send(text).is_err() {
                return;
            }
            line.clear();
        }
    });
    receiver
}

fn read_plan(file: &str) -> Result<Plan, String> {
    let content =
        fs::read_to_string(file).map_err(|error| format!("Cannot read {file}: {error}"))?;
    Plan::read(&content)
}

async fn open_store() -> Result<Arc<PgStore>, String> {
    let url = env::var("HOBHA_DATABASE_URL").unwrap_or_else(|_| DEVELOPMENT_DATABASE.to_owned());
    println!("Opening the database...");
    match PgStore::open(&url).await {
        Ok(store) => Ok(Arc::new(store)),
        Err(error) => Err(format!(
            "Cannot open the database: {error}\n\
             Start Docker Desktop, and then:  docker compose up -d --wait"
        )),
    }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
