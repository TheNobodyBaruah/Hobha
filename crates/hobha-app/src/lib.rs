//! Everything behind the window: opens the database, the keychain and the local API in the right order,
//! and closes them in the opposite one. It knows nothing about windows, so it can be tested without one.

mod secrets;

use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use hobha_domain::SessionId;
use hobha_embed::{LocalModel, SEARCH_MODEL};
use hobha_ingest::{READ_DOCUMENT, Reader};
use hobha_media::{Encrypted, Ffmpeg, Recorder, Speakers, disk};
use hobha_orchestrator::SystemClock;
use hobha_sandbox::Container;
use hobha_server::{Options, Problem, SavedModels, Server, StartError};
use hobha_store::{ManagedError, ManagedPostgres, PgStore, PostgresHome, Secrets, StoreError};
use hobha_tools::Web;
use hobha_voice::{Google, Kokoro, VOICES};
use tokio::sync::{Mutex, watch};
use tokio::time::{Instant, sleep, timeout};
use uuid::Uuid;

pub use hobha_domain::SessionId as ConversationId;
pub use hobha_media::{AppWindow, Player, Silent};
pub use hobha_server::Exported;
pub use secrets::Keychain;
pub use uuid::Uuid as RecordingId;

/// How long to wait for a Hobha that was closed a moment ago and is still saving.
const CLOSING_LIMIT: Duration = Duration::from_secs(30);
/// Longer than Postgres may take to stop, and longer than its first start on a slow computer.
const CLOSE_LIMIT: Duration = Duration::from_secs(60);
/// Shorter than `CLOSE_LIMIT`, because a conversation that is starting closes only after it.
const KEYCHAIN_LIMIT: Duration = Duration::from_secs(30);

pub enum Database {
    /// Hobha starts its own (PRD section 4.3).
    Managed {
        /// Postgres's own `bin`, `lib` and `share`.
        programs: PathBuf,
        /// Where the data goes.
        home: PathBuf,
    },
    /// Another server, for development. The address contains a password, so never print it.
    External(String),
}

pub struct Setup {
    pub database: Database,
    /// Where the database's password and the providers' keys are kept (SEC-01).
    pub secrets: Arc<dyn Secrets>,
    pub allowed_origins: Vec<String>,
    pub helpers: Helpers,
    /// Where the files go that agents write.
    pub workspaces: PathBuf,
    pub speakers: Arc<dyn Speakers>,
    pub recording: Recording,
}

/// What a recording needs (REC-01).
pub struct Recording {
    /// It may still open later.
    pub window: Arc<AppWindow>,
    /// The folder with ffmpeg.
    pub ffmpeg: PathBuf,
    /// Where the videos go, unless the user chooses another folder.
    pub videos: PathBuf,
}

/// What works in processes of its own, see [`was_helper`]: reading files, the search model and the voices.
pub struct Helpers {
    /// Hobha's own program. It is started again as a helper.
    pub program: PathBuf,
    /// The folder with ONNX Runtime, on Windows. On the other systems it is a part of Hobha.
    pub runtime: PathBuf,
    /// Where the search model goes when the user downloads it.
    pub search_model: PathBuf,
    /// The same for the voices.
    pub voices: PathBuf,
}

/// If this program was started as a helper, does that work and says `true`. Then it has to end.
///
/// A broken file can crash whoever reads it, and models do not give their memory back. So each of them has a process
/// of its own.
#[must_use]
pub fn was_helper() -> bool {
    let mut given = env::args_os().skip(1);
    let Some(work) = given.next() else {
        return false;
    };
    // If this fails, whoever waits for the answer notices that it is missing.
    if work == READ_DOCUMENT {
        let kind = given.next().unwrap_or_default();
        let _ = hobha_ingest::answer(kind.to_str());
    } else if work == SEARCH_MODEL {
        let _ = hobha_embed::answer(given);
    } else if work == VOICES {
        let _ = hobha_voice::answer(given);
    } else {
        return false;
    }
    true
}

/// How the window reaches the local API. The token opens everything, so never print this.
#[derive(Clone, serde::Serialize, ts_rs::TS)]
pub struct Connection {
    pub address: String,
    pub token: String,
}

/// Why Hobha could not open, in words for the user.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("Hobha is closing.")]
    Closing,
    #[error(
        "Your conversations are still on this computer, but the password that opens them is missing \
         from the computer's keychain. Hobha has not changed anything."
    )]
    PasswordLost,
    #[error("Hobha could not use this computer's keychain, where it keeps the database password.")]
    Keychain(String),
    #[error("Hobha could not start its database.")]
    Postgres(#[source] ManagedError),
    #[error("Hobha could not open its database.")]
    Store(#[source] StoreError),
    #[error("Hobha could not start.")]
    Server(#[source] StartError),
}

/// A [`Failure`], as the window shows it.
#[derive(Debug, serde::Serialize, ts_rs::TS)]
pub struct OpenProblem {
    pub message: String,
    /// The technical reason, for whoever helps the user.
    pub details: Option<String>,
}

impl From<Failure> for OpenProblem {
    fn from(failure: Failure) -> OpenProblem {
        OpenProblem {
            message: failure.to_string(),
            details: failure.details(),
        }
    }
}

impl From<Problem> for OpenProblem {
    fn from(problem: Problem) -> OpenProblem {
        OpenProblem {
            message: problem.message,
            details: None,
        }
    }
}

impl Failure {
    fn details(&self) -> Option<String> {
        match self {
            Failure::Closing | Failure::PasswordLost => None,
            Failure::Keychain(problem) => Some(problem.clone()),
            Failure::Postgres(error) => Some(error.to_string()),
            Failure::Store(error) => Some(error.to_string()),
            Failure::Server(error) => Some(error.to_string()),
        }
    }
}

/// Hobha without its window.
pub struct App {
    setup: Setup,
    state: Mutex<State>,
    closing: watch::Sender<bool>,
}

enum State {
    Closed,
    Open(Box<Open>),
    /// Nothing opens any more.
    Closing,
}

struct Open {
    server: Server,
    store: Arc<PgStore>,
    postgres: Option<ManagedPostgres>,
}

impl App {
    #[must_use]
    pub fn new(setup: Setup) -> App {
        App {
            setup,
            state: Mutex::new(State::Closed),
            closing: watch::Sender::new(false),
        }
    }

    /// Opens everything the first time. After a failure, calling it again tries again.
    pub async fn connection(&self) -> Result<Connection, Failure> {
        // Held until everything is open, so that two calls cannot open it twice.
        let mut state = self.state.lock().await;
        if matches!(*state, State::Closed) {
            *state = State::Open(Box::new(self.open().await?));
        }
        match &*state {
            State::Open(open) => {
                // Nobody knows yet what this page will show (LIV-06).
                open.server.page_opens();
                Ok(Connection {
                    address: open.server.address().to_owned(),
                    token: open.server.token().expose().to_owned(),
                })
            }
            State::Closed | State::Closing => Err(Failure::Closing),
        }
    }

    /// A conversation as one file (HIST-07). It is complete when this returns, so that nothing here
    /// waits while the user decides where to put it.
    pub async fn export(&self, id: SessionId) -> Result<Exported, OpenProblem> {
        match &*self.state.lock().await {
            State::Open(open) => Ok(open.server.export(id).await?),
            State::Closed | State::Closing => Err(Failure::Closing.into()),
        }
    }

    /// The folder with the files that agents wrote in a conversation, for the user to look at.
    pub async fn folder(&self, id: SessionId) -> Result<PathBuf, OpenProblem> {
        match &*self.state.lock().await {
            State::Open(open) => open.server.folder(id).await.ok_or_else(|| OpenProblem {
                message: "There are no files in this conversation.".into(),
                details: None,
            }),
            State::Closed | State::Closing => Err(Failure::Closing.into()),
        }
    }

    /// Where a video is, for the user to look at (REC-03).
    pub async fn video(&self, id: Uuid) -> Result<PathBuf, OpenProblem> {
        match &*self.state.lock().await {
            State::Open(open) => Ok(open.server.video(id).await?),
            State::Closed | State::Closing => Err(Failure::Closing.into()),
        }
    }

    /// Where new videos go (REC-02).
    pub async fn videos_folder(&self) -> Result<PathBuf, OpenProblem> {
        match &*self.state.lock().await {
            State::Open(open) => Ok(open.server.videos_folder().await?),
            State::Closed | State::Closing => Err(Failure::Closing.into()),
        }
    }

    pub async fn choose_videos_folder(&self, folder: &Path) -> Result<(), OpenProblem> {
        match &*self.state.lock().await {
            State::Open(open) => Ok(open.server.choose_videos_folder(folder).await?),
            State::Closed | State::Closing => Err(Failure::Closing.into()),
        }
    }

    /// Saves and closes everything. If Postgres is just starting, that finishes first, because stopping
    /// halfway would leave it running. Calling this twice does no harm.
    pub async fn close(&self) {
        self.closing.send_replace(true);
        let closing = async {
            let mut state = self.state.lock().await;
            if let State::Open(open) = std::mem::replace(&mut *state, State::Closing) {
                open.close().await;
            }
        };
        if timeout(CLOSE_LIMIT, closing).await.is_err() {
            eprintln!("Hobha did not close in time. The next start repairs what is left.");
        }
    }

    async fn open(&self) -> Result<Open, Failure> {
        let (url, postgres) = match &self.setup.database {
            Database::External(url) => (url.clone(), None),
            Database::Managed { programs, home } => {
                let secrets = &self.setup.secrets;
                // Both can take long, the second because it may ask the user to unlock the keychain.
                let prepare = async {
                    let home = lock(home).await.map_err(Failure::Postgres)?;
                    let password =
                        secrets::database_password(secrets.clone(), home.has_database()).await?;
                    Ok((home, password))
                };
                let mut closing = self.closing.subscribe();
                let (home, password) = tokio::select! {
                    prepared = prepare => prepared?,
                    _ = closing.wait_for(|closing| *closing) => return Err(Failure::Closing),
                };
                let postgres = ManagedPostgres::start(programs, home, &password)
                    .await
                    .map_err(Failure::Postgres)?;
                (postgres.url(), Some(postgres))
            }
        };
        let store = match PgStore::open(&url).await {
            Ok(store) => Arc::new(store),
            Err(error) => {
                stop(postgres).await;
                return Err(Failure::Store(error));
            }
        };
        let (helpers, recording) = (&self.setup.helpers, &self.setup.recording);
        let options = Options {
            store: store.clone(),
            clock: Arc::new(SystemClock),
            connect: Arc::new(SavedModels {
                saved: store.clone(),
                secrets: self.setup.secrets.clone(),
                keychain_limit: KEYCHAIN_LIMIT,
            }),
            saved: store.clone(),
            added: store.clone(),
            documents: store.clone(),
            reader: Arc::new(Reader::new(helpers.program.clone())),
            model: Arc::new(LocalModel::new(
                helpers.program.clone(),
                helpers.runtime.clone(),
                helpers.search_model.clone(),
            )),
            voices: Arc::new(Kokoro::new(
                helpers.program.clone(),
                helpers.runtime.clone(),
                helpers.voices.clone(),
            )),
            cloud_voices: Arc::new(Google),
            secrets: self.setup.secrets.clone(),
            web: Arc::new(Web::new().expect("the parts for secure connections are built in")),
            sandbox: Arc::new(Container::default()),
            speakers: self.setup.speakers.clone(),
            recorder: Arc::new(Recorder {
                ffmpeg: Arc::new(Ffmpeg::new(&recording.ffmpeg)),
                window: recording.window.clone(),
                speakers: self.setup.speakers.clone(),
                free_space: disk(),
                dial: Arc::new(Encrypted),
            }),
            recordings: store.clone(),
            videos: recording.videos.clone(),
            workspaces: self.setup.workspaces.clone(),
            allowed_origins: self.setup.allowed_origins.clone(),
        };
        match Server::start(options).await {
            Ok(server) => Ok(Open {
                server,
                store,
                postgres,
            }),
            Err(error) => {
                store.close().await;
                stop(postgres).await;
                Err(Failure::Server(error))
            }
        }
    }
}

impl Open {
    async fn close(self) {
        self.server.shutdown().await;
        self.store.close().await;
        stop(self.postgres).await;
    }
}

/// If it does not stop, the next start finds it and tries again.
async fn stop(postgres: Option<ManagedPostgres>) {
    if let Some(postgres) = postgres
        && let Err(error) = postgres.stop().await
    {
        eprintln!("{error}");
    }
}

/// Someone who closes Hobha and opens it again at once should not see an error.
async fn lock(home: &Path) -> Result<PostgresHome, ManagedError> {
    let deadline = Instant::now() + CLOSING_LIMIT;
    loop {
        match PostgresHome::lock(home) {
            Err(ManagedError::AlreadyOpen) if Instant::now() < deadline => {
                sleep(Duration::from_millis(100)).await;
            }
            result => return result,
        }
    }
}
