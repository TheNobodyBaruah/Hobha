//! Runs bash commands inside a container, and never directly on the user's computer (TOOL-06).
//!
//! The container has no network and nothing of the computer in it. Files go in as copies, and Hobha decides which of
//! them it takes back.

mod archive;
mod bash;
mod container;
mod program;

use async_trait::async_trait;

pub use bash::{BASH, Bash};
pub use container::Container;

/// Runs commands somewhere where they can do no harm.
#[async_trait]
pub trait Sandbox: Send + Sync {
    /// Looks anew each time, which can take some seconds.
    async fn state(&self) -> State;

    /// Downloads the system that the commands run in. The error is for the user.
    async fn get_image(&self) -> Result<(), String>;

    /// Dropping the future ends the command. The error is for the model.
    async fn run(&self, command: &str, files: &[File]) -> Result<Ran, String>;
}

/// Can commands be run now?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Neither Docker nor Podman is installed.
    NoProgram,
    NotRunning,
    /// Docker for Windows can also run containers with Windows inside. Hobha needs those with Linux.
    WindowsContainers,
    /// The system for the commands was not downloaded yet.
    NoImage,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub content: Vec<u8>,
}

/// How a command went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// What it wrote, and also what it complained about.
    pub output: String,
    /// Without one, it took too long and was stopped.
    pub code: Option<i32>,
    pub files: Files,
}

/// What was in the folder at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Files {
    There {
        files: Vec<File>,
        /// Names of folders, links and other things that Hobha does not take.
        left_out: Vec<String>,
    },
    /// Nobody could look, for example because the command left too many programs behind.
    Unknown,
    /// Too many files, or too large ones.
    TooMuch,
}

impl Default for Files {
    fn default() -> Files {
        Files::There {
            files: Vec::new(),
            left_out: Vec::new(),
        }
    }
}
