//! Hobha without its window, to try it by hand: `cargo run -p hobha-app --example without_window -- FOLDER`.
//! It keeps everything in FOLDER, prints how to reach the local API, and closes when its input ends.
//! `HOBHA_POSTGRES_DIR` and, on Windows, `HOBHA_ONNXRUNTIME_DIR` say where the programs are that it needs.

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, io};

use hobha_app::{App, Database, Helpers, Recording, Setup, Silent, was_helper};
use hobha_testkit::Notebook;

#[tokio::main]
async fn main() {
    if was_helper() {
        return;
    }
    let folder = |name: &str| PathBuf::from(env::var_os(name).unwrap_or_default());
    let home = PathBuf::from(env::args_os().nth(1).expect("a folder for everything"));
    let app = App::new(Setup {
        database: Database::Managed {
            programs: folder("HOBHA_POSTGRES_DIR"),
            home: home.join("database"),
        },
        // Forgotten at the end, so each start needs a new folder. The computer's own keychain stays as it is.
        secrets: Arc::new(Notebook::default()),
        allowed_origins: vec!["http://localhost:5173".into()],
        helpers: Helpers {
            program: env::current_exe().unwrap(),
            runtime: folder("HOBHA_ONNXRUNTIME_DIR"),
            search_model: home.join("search-model"),
            voices: home.join("voices"),
        },
        workspaces: home.join("workspaces"),
        speakers: Arc::new(Silent),
        // There is no window, so nothing can be recorded.
        recording: Recording {
            window: Arc::default(),
            ffmpeg: folder("HOBHA_FFMPEG_DIR"),
            videos: home.join("videos"),
        },
    });
    match app.connection().await {
        Ok(connection) => println!("{} {}", connection.address, connection.token),
        Err(failure) => println!("{failure}"),
    }
    let _ = io::stdin().read_line(&mut String::new());
    app.close().await;
}
