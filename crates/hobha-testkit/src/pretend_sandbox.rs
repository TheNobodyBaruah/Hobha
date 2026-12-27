use std::sync::Mutex;

use async_trait::async_trait;
use hobha_sandbox::{File, Ran, Sandbox, State};
use tokio::sync::Notify;

/// Runs nothing, and remembers what it was asked to run.
pub struct PretendSandbox {
    pub now: Mutex<State>,
    pub ran: Mutex<Vec<(String, Vec<File>)>>,
    /// What every command gives.
    pub gives: Mutex<Result<Ran, String>>,
    /// The download waits for this, and then ends so.
    pub download: Notify,
    pub downloaded: Mutex<Result<(), String>>,
    pub times_downloaded: Mutex<usize>,
}

impl PretendSandbox {
    #[must_use]
    pub fn new(now: State, gives: Ran) -> PretendSandbox {
        PretendSandbox {
            now: Mutex::new(now),
            ran: Mutex::default(),
            gives: Mutex::new(Ok(gives)),
            download: Notify::new(),
            downloaded: Mutex::new(Ok(())),
            times_downloaded: Mutex::default(),
        }
    }

    pub fn commands(&self) -> Vec<String> {
        let ran = self.ran.lock().unwrap();
        ran.iter().map(|(command, _)| command.clone()).collect()
    }
}

#[async_trait]
impl Sandbox for PretendSandbox {
    async fn state(&self) -> State {
        *self.now.lock().unwrap()
    }

    async fn get_image(&self) -> Result<(), String> {
        *self.times_downloaded.lock().unwrap() += 1;
        self.download.notified().await;
        let end = self.downloaded.lock().unwrap().clone();
        if end.is_ok() {
            *self.now.lock().unwrap() = State::Ready;
        }
        end
    }

    async fn run(&self, command: &str, files: &[File]) -> Result<Ran, String> {
        let asked = (command.to_owned(), files.to_vec());
        self.ran.lock().unwrap().push(asked);
        self.gives.lock().unwrap().clone()
    }
}
