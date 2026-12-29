//! The speech trait, with local and cloud voices.
//!
//! Ten voices run on this computer (VOI-01), and thirty at Google (VOI-02). They speak English only (VOI-12).

mod engine;
mod files;
mod gemini;
mod loudness;
mod pieces;
mod process;
mod text;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use hobha_domain::{Speed, Voice};
use hobha_llm::Usage;
use hobha_onnx::DownloadError;
use tokio::sync::Mutex;
use tokio::task::spawn_blocking;
use tokio::time::sleep;

pub use gemini::{CloudVoices, Gemini, Google};
pub use hobha_onnx::{ModelFile, Source};
pub use pieces::{Piece, Pieces};
pub use process::{VOICES, answer};

use process::Remote;

/// How many moments of sound make one second.
pub const RATE: usize = 24_000;

/// The voices need about half a gigabyte of memory, so they are closed when nobody has needed them for this long.
const IDLE: Duration = Duration::from_secs(120);

/// What somebody says, as sound in one channel. It can be a little louder than 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Speech {
    /// Empty if there is nothing in the text that can be read aloud.
    pub sound: Vec<f32>,
    /// Words that were left out, because the voices cannot read their script.
    pub unspoken: Vec<String>,
    /// What a service has to be paid for it. `None` for a voice on this computer.
    pub spent: Option<Spent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spent {
    pub model: &'static str,
    pub usage: Usage,
}

/// In words for the user, and with the technical reason for whoever helps them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message} ({details})")]
pub struct VoiceProblem {
    pub message: &'static str,
    pub details: String,
    /// Could the same text work at once, if it is tried again?
    pub try_again: bool,
}

/// Something that can read a text aloud, on this computer or elsewhere (VOI-02).
#[async_trait]
pub trait SpeechSynth: Send + Sync {
    async fn speak(&self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, VoiceProblem>;
}

/// Voices whose files are on this computer. The user is asked before they are downloaded.
#[async_trait]
pub trait LocalVoices: SpeechSynth {
    /// How much there is to download, in bytes.
    fn size(&self) -> u64;
    fn are_here(&self) -> bool;
    /// `so_far` is told how many bytes have come.
    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), VoiceProblem>;
}

/// Kokoro-82M, made smaller. It runs in a process of its own, and says one thing at a time.
pub struct Kokoro {
    /// It must call [`answer`] when it is started with [`VOICES`].
    program: PathBuf,
    /// The folder with ONNX Runtime. Only Windows needs it.
    runtime: PathBuf,
    /// Where its files are, or will be.
    home: PathBuf,
    source: Source,
    open: Arc<Mutex<Option<Remote>>>,
    /// How often it was asked something, so that it is closed only if nobody has asked again.
    asked: Arc<AtomicU64>,
}

impl Kokoro {
    #[must_use]
    pub fn new(program: PathBuf, runtime: PathBuf, home: PathBuf) -> Kokoro {
        Kokoro {
            program,
            runtime,
            home,
            source: files::usual(),
            open: Arc::default(),
            asked: Arc::default(),
        }
    }

    /// For tests, which have their own files.
    #[must_use]
    pub fn with_source(self, source: Source) -> Kokoro {
        Kokoro { source, ..self }
    }

    /// Does its process run? This waits until it has finished what it does now.
    pub async fn is_open(&self) -> bool {
        self.open.lock().await.is_some()
    }
}

/// Closes the voices after a while, unless somebody asks them something meanwhile.
fn close_later(open: Arc<Mutex<Option<Remote>>>, asked: Arc<AtomicU64>) {
    let now = asked.load(Ordering::Relaxed);
    tokio::spawn(async move {
        sleep(IDLE).await;
        let mut open = open.lock().await;
        if asked.load(Ordering::Relaxed) == now {
            *open = None;
        }
    });
}

#[async_trait]
impl SpeechSynth for Kokoro {
    async fn speak(&self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, VoiceProblem> {
        let mut open = self.open.clone().lock_owned().await;
        self.asked.fetch_add(1, Ordering::Relaxed);
        let (again, asked) = (self.open.clone(), self.asked.clone());
        let folders = [&self.program, &self.runtime, &self.home].map(Clone::clone);
        let text = text.to_owned();
        // On a thread of its own, because it takes long and would hold up everything else here.
        let work = spawn_blocking(move || {
            let [program, runtime, home] = folders;
            let mut remote = match open.take() {
                Some(remote) => remote,
                None => Remote::start(&program, &runtime, &home)?,
            };
            // It goes back only if this works, so that a broken one is started anew.
            let speech = remote.speak(&text, voice, speed)?;
            *open = Some(remote);
            // Here, and not where the answer is waited for: whoever asked may be gone by now.
            close_later(again, asked);
            Ok(speech)
        });
        work.await
            .unwrap_or_else(|crash| Err(crash.to_string()))
            .map_err(|details: String| VoiceProblem {
                message: "The voices could not be used.",
                details,
                try_again: true, // after a crash, its process is started anew only for the next text
            })
    }
}

#[async_trait]
impl LocalVoices for Kokoro {
    fn size(&self) -> u64 {
        self.source.size()
    }

    fn are_here(&self) -> bool {
        self.source.is_in(&self.home)
    }

    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), VoiceProblem> {
        let done = self.source.download(&self.home, so_far).await;
        done.map_err(not_here)
    }
}

fn not_here(error: DownloadError) -> VoiceProblem {
    let (message, details) = match error {
        DownloadError::NotReached(why) => (
            "The voices could not be downloaded. Is this computer online?",
            why,
        ),
        DownloadError::NotSaved(why) => {
            ("The voices could not be saved. Is there enough space?", why)
        }
        DownloadError::NotTheSame(why) => (
            "What was downloaded are not the voices that Hobha expects, so they were not used.",
            why,
        ),
    };
    VoiceProblem {
        message,
        details,
        try_again: false,
    }
}

/// Speaks in this process, for trying it by hand. The app uses [`Kokoro`].
pub struct SpeaksHere(engine::Engine);

impl SpeaksHere {
    pub fn open(runtime: &Path, home: &Path) -> Result<SpeaksHere, String> {
        Ok(SpeaksHere(engine::Engine::open(runtime, home)?))
    }

    pub fn speak(&mut self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, String> {
        self.0.speak(text, voice, speed)
    }

    /// Exactly these numbers, to compare the model with the example of its makers.
    pub fn say(&mut self, numbers: &[i64], voice: Voice) -> Result<Vec<f32>, String> {
        self.0.say(numbers, voice, Speed::Usual)
    }
}
