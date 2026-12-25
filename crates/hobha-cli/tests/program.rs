//! Phase 1's "Done when", with the real program, the real database and the mock model.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use hobha_domain::{EndReason, Event, EventPayload, SessionId, SessionStatus};
use hobha_store::{EventStore, PgStore};
use hobha_testkit::with_database;

/// The program, running in a conversation.
struct Program {
    child: Child,
    keyboard: ChildStdin,
    output: BufReader<ChildStdout>,
    /// Every line so far.
    seen: Vec<String>,
}

impl Program {
    fn start(url: &str, arguments: &[&str]) -> Program {
        let mut child = Command::new(env!("CARGO_BIN_EXE_hobha-cli"))
            .args(arguments)
            .env("HOBHA_DATABASE_URL", url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Program {
            keyboard: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            seen: Vec::new(),
        }
    }

    /// The next line, or `None` when the program has closed.
    fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        if self.output.read_line(&mut line).unwrap() == 0 {
            return None;
        }
        let line = line.trim_end().to_owned();
        self.seen.push(line.clone());
        Some(line)
    }

    fn wait_for(&mut self, text: &str) {
        while let Some(line) = self.line() {
            if line.contains(text) {
                return;
            }
        }
        panic!(
            "the program closed before it said {text:?}: {:#?}",
            self.seen
        );
    }

    fn types(&mut self, line: &str) {
        writeln!(self.keyboard, "{line}").unwrap();
    }

    fn closes_well(&mut self) {
        while self.line().is_some() {}
        assert!(self.child.wait().unwrap().success());
    }

    fn id(&self) -> SessionId {
        let id = self.seen.iter().find_map(|line| line.strip_prefix("ID: "));
        SessionId(id.unwrap().parse().unwrap())
    }

    fn messages(&self) -> Vec<String> {
        let mut lines = self.seen.iter();
        lines.by_ref().find(|line| line.starts_with("ID: "));
        let speakers = ["You", "Sam", "Riya", "Tom"];
        let is_message = |line: &&String| speakers.iter().any(|name| line.starts_with(name));
        lines.filter(is_message).cloned().collect()
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill(); // in case a test failed halfway
        let _ = self.child.wait();
    }
}

/// The mock example, with other limits.
fn file(name: &str, limits: &str) -> String {
    let example = include_str!("../examples/mock.toml");
    assert!(example.contains("turns = 9"));
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, example.replace("turns = 9", limits)).unwrap();
    path.to_str().unwrap().to_owned()
}

fn texts(events: &[Event]) -> Vec<&str> {
    let texts = events.iter().filter_map(|event| match &event.payload {
        EventPayload::MessageCommitted { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn phase_1_a_forced_kill_loses_nothing_that_was_shown() {
    with_database(async |url| {
        let file = file("kill.toml", "turns = 9");
        let mut first = Program::start(&url, &["run", &file]);
        for _ in 0..4 {
            first.wait_for("Mock reply");
        }
        first.child.kill().unwrap();
        while first.line().is_some() {}
        let shown = first.messages();
        assert!(shown.len() >= 4);

        let store = PgStore::open(&url).await.unwrap();
        let before = store.events(first.id()).await.unwrap();
        for (shown, saved) in shown.iter().zip(texts(&before)) {
            assert!(shown.ends_with(saved), "{shown} is not {saved}");
        }
        assert!(texts(&before).len() >= shown.len());

        // A new conversation does not disturb the interrupted one.
        let second = Command::new(env!("CARGO_BIN_EXE_hobha-cli"))
            .args(["run", &file])
            .env("HOBHA_DATABASE_URL", &url)
            .output()
            .unwrap();
        assert!(!second.status.success());
        let id = first.id().0.to_string();
        assert!(String::from_utf8_lossy(&second.stderr).contains(&id));

        let mut again = Program::start(&url, &["resume", &id, &file]);
        again.closes_well();
        let after = store.events(first.id()).await.unwrap();
        assert_eq!(after[..before.len()], before);
        let session = store.session(first.id()).await.unwrap();
        assert_eq!(session.status, SessionStatus::Ended);
        assert_eq!(session.end_reason, Some(EndReason::TurnLimit));
        store.close().await;
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn phase_1_the_same_run_is_repeatable() {
    with_database(async |url| {
        let file = file("repeat.toml", "turns = 6");
        let run = || {
            let mut program = Program::start(&url, &["run", &file]);
            program.closes_well();
            assert_eq!(program.messages().len(), 6);
            program.seen.retain(|line| !line.starts_with("ID: "));
            program.seen.clone()
        };
        assert_eq!(run(), run());
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn run_06_the_user_joins_in_and_stops_within_2_seconds() {
    with_database(async |url| {
        let file = file("stop.toml", "");
        let mut program = Program::start(&url, &["run", &file]);
        program.wait_for("Sam is thinking");
        program.types("@Tom, and you?");
        program.wait_for("[Received");
        program.wait_for("You (to Tom): and you?");
        program.wait_for("Mock reply");
        assert!(program.seen.last().unwrap().starts_with("Tom: "));

        let pressed = Instant::now();
        program.types("/stop");
        program.closes_well();
        assert!(pressed.elapsed() < Duration::from_secs(2));

        let store = PgStore::open(&url).await.unwrap();
        let session = store.session(program.id()).await.unwrap();
        assert_eq!(session.end_reason, Some(EndReason::UserStopped));
        assert_eq!(session.status, SessionStatus::Ended);
        store.close().await;
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn run_07_the_time_limit_ends_the_program() {
    with_database(async |url| {
        let file = file("time.toml", "minutes = 0.05"); // 3 seconds
        let started = Instant::now();
        let mut program = Program::start(&url, &["run", &file]);
        program.closes_well();
        let took = started.elapsed();
        assert!(took > Duration::from_secs(3) && took < Duration::from_secs(20));
        assert!(
            program
                .seen
                .iter()
                .any(|line| line.contains("the time is up"))
        );
    })
    .await;
}

/// Leaving with Ctrl+C is not Stop: the conversation can go on later.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_5_1_ctrl_c_leaves_the_conversation_paused() {
    with_database(async |url| {
        let file = file("leave.toml", "turns = 9");
        let mut program = Program::start(&url, &["run", &file]);
        program.wait_for("Riya is thinking");
        let pid = program.child.id().to_string();
        let sent = Command::new("kill").args(["-INT", &pid]).status();
        assert!(sent.unwrap().success());
        program.closes_well();
        assert!(program.seen.iter().any(|line| line.contains("resume")));

        let store = PgStore::open(&url).await.unwrap();
        let session = store.session(program.id()).await.unwrap();
        assert_eq!(session.status, SessionStatus::Paused);
        store.close().await;
    })
    .await;
}

/// The saved name goes into new conversations, unless the file says another one.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn agt_05_the_users_name_is_kept_for_new_conversations() {
    with_database(async |url| {
        for (saved, in_file, expected) in [
            (" Asha\n", "", Some("Asha")),
            ("Asha", "user_name = \"Mina\"", Some("Mina")),
            ("", "", None),
        ] {
            Program::start(&url, &["name", saved]).closes_well();
            let file = file("name.toml", &format!("turns = 1\n{in_file}"));
            let mut program = Program::start(&url, &["run", &file]);
            program.closes_well();
            let store = PgStore::open(&url).await.unwrap();
            let setup = store.setup(program.id()).await.unwrap();
            assert_eq!(setup.user_name.as_deref(), expected);
            store.close().await;
        }
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn run_02_the_user_picks_who_speaks() {
    with_database(async |url| {
        let file = file("picks.toml", "turns = 2\nuser_picks = true");
        let mut program = Program::start(&url, &["run", &file]);
        for name in ["Tom", "Riya"] {
            program.wait_for("Waiting for you");
            program.types(&format!("/next {name}"));
            program.wait_for(&format!("{name}: "));
        }
        program.closes_well();
    })
    .await;
}
