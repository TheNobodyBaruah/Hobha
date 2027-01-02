//! The local REST API and event stream (PRD section 10).
//!
//! The screen talks to Hobha only through this. It listens on this computer alone, and every request
//! needs the token made at launch, so that a web page in the user's browser cannot control Hobha
//! (SEC-02).

mod added;
mod api;
mod commands;
mod documents;
mod export;
mod guard;
mod holding;
mod http_tools;
mod mcp;
mod models;
mod problem;
mod recall;
mod rooms;
mod saved;
mod sound;
mod stream;
mod studio;
mod tools;
mod voices;
mod web;
mod wire;
mod workspaces;
mod youtube;

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use hobha_context::SearchModel;
use hobha_domain::SessionId;
use hobha_ingest::ReadFile;
use hobha_media::{RecordWindow, Speakers};
use hobha_orchestrator::{Clock, Connect, recover};
use hobha_sandbox::Sandbox;
use hobha_store::{AddedTools, Documents, EventStore, Recordings, SavedItems, Secrets, StoreError};
use hobha_tools::GetPage;
use hobha_voice::{CloudVoices, LocalVoices};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use uuid::Uuid;

pub use export::Exported;
pub use guard::Token;
pub use models::SavedModels;
pub use problem::{Problem, Reason};
pub use wire::{
    AftertalkRequest, AftertalkView, AgentView, AppChoices, ApprovalRequest, ApprovedTool,
    ComeBackRequest, ConfirmRequest, Covered, DocumentView, FoundMessage, FoundPiece,
    GoLiveRequest, GrantRequest, Held, HiddenView, HoldingView, HttpToolRequest, HttpToolView,
    Knows, LastRecording, LibraryEntry, LibraryPage, LinkRequest, LiveView, McpServerRequest,
    McpServerView, McpToolState, McpToolView, McpToolWords, McpToolsRequest, NewAgentRequest,
    NewSessionRequest, NewVariable, NewWay, PickRequest, PromptPreview, ProviderRequest,
    ProviderView, RecordRequest, RecorderView, RecordingView, RunningView, SampleRequest,
    SandboxState, SandboxView, SavedAgentRequest, SayRequest, SearchModelView, SearchRequest,
    SearchView, SessionView, ShotRequest, SkipRequest, StreamLink, StreamRequest, StreamView,
    ThinkingSupport, ThinkingView, ToolSource, ToolView, UncoverRequest, Update, VideoState,
    VoiceView, VoicesView, WebSearchRequest, WebSearchView,
};

use guard::Guard;
use rooms::Rooms;

/// How long requests that are still being answered may take when the app closes.
const LAST_REQUESTS: Duration = Duration::from_secs(3);

pub struct Options {
    pub store: Arc<dyn EventStore>,
    pub saved: Arc<dyn SavedItems>,
    pub added: Arc<dyn AddedTools>,
    /// Where keys are kept.
    pub secrets: Arc<dyn Secrets>,
    pub clock: Arc<dyn Clock>,
    pub connect: Arc<dyn Connect>,
    pub documents: Arc<dyn Documents>,
    /// Turns files into text.
    pub reader: Arc<dyn ReadFile>,
    /// Finds pieces of documents by their meaning.
    pub model: Arc<dyn SearchModel>,
    /// Gets pages from the internet, and only from there (SEC-04).
    pub web: Arc<dyn GetPage>,
    /// Runs the commands of agents (TOOL-06).
    pub sandbox: Arc<dyn Sandbox>,
    /// They read aloud what agents say.
    pub voices: Arc<dyn LocalVoices>,
    /// The same at Google, with the key of the user.
    pub cloud_voices: Arc<dyn CloudVoices>,
    /// Where everything is heard.
    pub speakers: Arc<dyn Speakers>,
    /// Records the window.
    pub recorder: Arc<dyn RecordWindow>,
    /// Which videos there are.
    pub recordings: Arc<dyn Recordings>,
    /// Where the videos go, if the user has not chosen another folder (REC-02).
    pub videos: PathBuf,
    /// Where the files go that agents write, with a folder for each conversation.
    pub workspaces: PathBuf,
    /// The app window's own origin, such as `tauri://localhost`. Pages from anywhere else are refused.
    pub allowed_origins: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("cannot listen on this computer: {0}")]
    Listen(#[from] std::io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the computer gave no random numbers: {0}")]
    Random(#[from] getrandom::Error),
}

pub struct Server {
    address: String,
    token: Token,
    rooms: Arc<Rooms>,
    closing: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl Server {
    /// Pauses whatever a crash left running, forgets files that no conversation uses, and then listens on a
    /// free port.
    pub async fn start(options: Options) -> Result<Server, StartError> {
        let token = Token::random()?;
        recover(options.store.clone(), options.clock.clone()).await?;
        options.documents.drop_unused_documents().await?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let host = listener.local_addr()?.to_string();
        let (closing, is_closing) = watch::channel(false);
        let guard = Guard::new(token.clone(), host.clone(), options.allowed_origins.clone());
        let rooms = Arc::new(Rooms::new(options, is_closing.clone()));
        rooms.workspaces.clean_up().await;
        rooms.store.save_tools(&tools::rows(&tools::own())).await?;
        rooms.added.refresh().await?;
        let settings = rooms.store.app_settings().await?;
        rooms.speakers.set(sound::chosen(&settings));
        rooms.voices.set(settings.voice_speed);
        tokio::spawn(rooms.library.clone().read_along(is_closing.clone()));
        tokio::spawn(rooms.clone().open_timed());
        // Read before anybody can begin a new one, which is an MKV as well.
        let unfinished = rooms.recordings_left().await?;
        tokio::spawn(rooms.clone().finish_recordings(unfinished));
        // So that the first look at the grid does not have to wait for it.
        let commands = rooms.commands.clone();
        tokio::spawn(async move { commands.look_if_needed().await });
        let app = api::router(rooms.clone(), Arc::new(guard));
        let task = tokio::spawn(async move {
            let serving = axum::serve(listener, app).with_graceful_shutdown(closed(is_closing));
            if let Err(error) = serving.await {
                eprintln!("The local API stopped: {error}");
            }
        });
        Ok(Server {
            address: format!("http://{host}"),
            token,
            rooms,
            closing,
            task,
        })
    }

    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    #[must_use]
    pub fn token(&self) -> &Token {
        &self.token
    }

    /// A conversation as one file. It is not in the local API, because the page never handles files.
    pub async fn export(&self, id: SessionId) -> Result<Exported, Problem> {
        export::export(&self.rooms, id).await
    }

    /// The folder with the files that agents wrote in a conversation, or nothing if there are none.
    pub async fn folder(&self, id: SessionId) -> Option<PathBuf> {
        let workspaces = &self.rooms.workspaces;
        (workspaces.count(id).await > 0).then(|| workspaces.folder(id))
    }

    /// The page begins anew, so whatever it said before about what is on the screen does not count any more (LIV-06).
    pub fn page_opens(&self) {
        self.rooms.studio.cover();
    }

    /// Where this video is. Not in the local API, because the page never handles files (SEC-07).
    pub async fn video(&self, id: Uuid) -> Result<PathBuf, Problem> {
        self.rooms.studio.video(id).await
    }

    /// Where new videos go (REC-02).
    pub async fn videos_folder(&self) -> Result<PathBuf, Problem> {
        self.rooms.videos_folder().await
    }

    pub async fn choose_videos_folder(&self, folder: &Path) -> Result<(), Problem> {
        self.rooms.choose_videos_folder(folder).await
    }

    /// Ends every event stream, and returns once each open conversation has been saved as paused.
    /// Close the store only after this.
    pub async fn shutdown(mut self) {
        let _ = self.closing.send(true);
        if timeout(LAST_REQUESTS, &mut self.task).await.is_err() {
            self.task.abort();
        }
        self.rooms.close().await;
    }
}

/// Waits until the app is closing.
async fn closed(mut closing: watch::Receiver<bool>) {
    // An error means that the server itself is gone, which is the same thing.
    let _ = closing.wait_for(|closing| *closing).await;
}
