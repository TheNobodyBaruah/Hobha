//! Where commands of agents run, and whether they can run now (TOOL-06).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_sandbox::{self as sandbox, File, Ran, Sandbox};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::api::App;
use crate::wire::{SandboxState, SandboxView};

/// How long the list of tools and a turn wait for Docker. It usually answers in about a second.
const PATIENCE: Duration = Duration::from_secs(2);

/// The sandbox, and what is known about it. Looking takes a second or more, so agents and the grid use what was found
/// out last.
pub struct Commands {
    sandbox: Arc<dyn Sandbox>,
    last: Mutex<Option<sandbox::State>>,
    download: Mutex<Download>,
}

#[derive(Default)]
struct Download {
    is_running: bool,
    problem: Option<String>,
}

impl Commands {
    pub fn new(sandbox: Arc<dyn Sandbox>) -> Commands {
        Commands {
            sandbox,
            last: Mutex::default(),
            download: Mutex::default(),
        }
    }

    pub fn are_ready(&self) -> bool {
        *self.last.lock().unwrap() == Some(sandbox::State::Ready)
    }

    /// Looks again only if it did not work the last time. The user may have started Docker meanwhile. If Docker is slow,
    /// nobody waits for it: the look goes on, and the next one who asks knows more.
    pub async fn look_if_needed(self: &Arc<Self>) -> bool {
        if !self.are_ready() {
            let commands = self.clone();
            let looking = tokio::spawn(async move { commands.state().await });
            let _ = timeout(PATIENCE, looking).await;
        }
        self.are_ready()
    }

    async fn download(self: Arc<Self>, mut closing: watch::Receiver<bool>) {
        let end = tokio::select! {
            end = self.sandbox.get_image() => end,
            _ = closing.wait_for(|closing| *closing) => return,
        };
        self.state().await;
        *self.download.lock().unwrap() = Download {
            is_running: false,
            problem: end.err(),
        };
    }
}

#[async_trait]
impl Sandbox for Commands {
    async fn state(&self) -> sandbox::State {
        let state = self.sandbox.state().await;
        *self.last.lock().unwrap() = Some(state);
        state
    }

    async fn get_image(&self) -> Result<(), String> {
        self.sandbox.get_image().await
    }

    async fn run(&self, command: &str, files: &[File]) -> Result<Ran, String> {
        let ran = self.sandbox.run(command, files).await;
        if ran.is_err() {
            self.state().await; // Docker may have been closed
        }
        ran
    }
}

pub async fn read_sandbox(State(rooms): App) -> Json<SandboxView> {
    let state = match rooms.commands.state().await {
        sandbox::State::NoProgram => SandboxState::NoProgram,
        sandbox::State::NotRunning => SandboxState::NotRunning,
        sandbox::State::WindowsContainers => SandboxState::WindowsContainers,
        sandbox::State::NoImage => SandboxState::NoImage,
        sandbox::State::Ready => SandboxState::Ready,
    };
    let download = rooms.commands.download.lock().unwrap();
    Json(SandboxView {
        state,
        is_loading: download.is_running,
        problem: download.problem.clone(),
    })
}

/// The user agreed to the download.
pub async fn get_image(State(rooms): App) -> StatusCode {
    let mut download = rooms.commands.download.lock().unwrap();
    if !download.is_running {
        *download = Download {
            is_running: true,
            problem: None,
        };
        tokio::spawn(rooms.commands.clone().download(rooms.closing()));
    }
    StatusCode::NO_CONTENT
}
