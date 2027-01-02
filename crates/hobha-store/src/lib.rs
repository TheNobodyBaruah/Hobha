//! Storage traits, Postgres queries and migrations.

mod added;
mod documents;
mod managed;
mod postgres;
mod recordings;
mod saved;
mod secrets;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hobha_domain::{
    AgentId, Avatar, Event, EventPayload, Grants, Participant, ReplayError, Role, Seq, Session,
    SessionId, SessionKind, SessionStatus, Settings, Speed, Thinking, Voice,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub use added::{
    AddedTool, AddedTools, HttpMethod, HttpParameter, HttpSettings, McpServer, ParameterShape,
    ServerWay, ToolFrom,
};
pub use documents::{
    Document, Documents, Meaning, MessagePiece, NewDocument, NewPiece, Outline, Piece, SearchIn,
    Unread,
};
pub use managed::{ManagedError, ManagedPostgres, PostgresHome};
pub use postgres::PgStore;
pub use recordings::{HeldBack, Recordings, SavedRecording, UNFINISHED_VIDEO};
pub use saved::{ProviderKind, SavedAgent, SavedItems, SavedProvider};
pub use secrets::Secrets;

/// Where conversations are kept. The app uses [`PgStore`]; tests can use the one in
/// `hobha-testkit`, which keeps everything in memory.
#[async_trait]
pub trait EventStore: Send + Sync {
    /// Saves a new draft and its first event, which it returns.
    async fn create(&self, new: &NewSession) -> Result<Event, StoreError>;

    /// Saves the next events of one conversation, and everything they change, in one step (ELM-04). If
    /// one is refused, nothing is saved.
    async fn append(&self, events: &[Event]) -> Result<(), StoreError>;

    /// Every event so far, oldest first.
    async fn events(&self, id: SessionId) -> Result<Vec<Event>, StoreError>;

    /// The current state, without reading all the events.
    async fn session(&self, id: SessionId) -> Result<Session, StoreError>;

    /// What the conversation was created with. Later changes to its settings are in its events.
    async fn setup(&self, id: SessionId) -> Result<NewSession, StoreError>;

    /// Conversations and after-talks in one of these states, oldest first.
    async fn with_status(&self, any_of: &[SessionStatus]) -> Result<Vec<SessionId>, StoreError>;

    /// The after-talks of this conversation, oldest first, each with who its agent was there.
    async fn aftertalks(&self, of: SessionId) -> Result<Vec<(AgentId, SessionId)>, StoreError>;

    /// The after-talks of all these conversations in which something was said, for the library (AFT-05). Those with the
    /// newest message come first. `words` are the ones that are searched for.
    async fn private_talks(
        &self,
        of: &[SessionId],
        words: &[String],
    ) -> Result<Vec<PrivateTalk>, StoreError>;

    /// Conversations, newest first (HIST-02). After-talks belong to them, and are not among them. But a conversation
    /// is also found by what was said in its after-talks.
    async fn find(&self, search: &Search) -> Result<Vec<Found>, StoreError>;

    /// Deletes a conversation with everything that belongs to it, also its after-talks and the documents
    /// that no other one uses (HIST-08). One that is running is refused.
    async fn delete(&self, id: SessionId) -> Result<(), StoreError>;

    /// Tells the store which tools there are. A grant for any other one is refused.
    async fn save_tools(&self, tools: &[ToolRow]) -> Result<(), StoreError>;

    async fn app_settings(&self) -> Result<AppSettings, StoreError>;

    async fn save_app_settings(&self, settings: &AppSettings) -> Result<(), StoreError>;
}

/// A tool, as far as the database has to know it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRow {
    pub name: String,
    pub description: String,
    pub input: serde_json::Value,
    pub dangerous: bool,
}

/// Which conversations to look for.
#[derive(Debug, Clone)]
pub struct Search {
    /// Parts of words, in capital or small letters. All of them are in the topic, or all of them in one
    /// message, also of an after-talk.
    pub words: Vec<String>,
    pub status: Option<SessionStatus>,
    /// To go on after the last one that was found before.
    pub older_than: Option<SessionId>,
    pub most: u32,
}

impl Search {
    /// The newest ones, whatever they are about.
    #[must_use]
    pub fn first(most: u32) -> Search {
        Search {
            words: Vec::new(),
            status: None,
            older_than: None,
            most,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub id: SessionId,
    /// The first message with all the words. Not one of an after-talk.
    pub message: Option<Seq>,
}

/// An after-talk, as the library lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct PrivateTalk {
    pub id: SessionId,
    pub parent: Parent,
    pub messages: u32,
    /// When something was said last.
    pub last_at: DateTime<Utc>,
    /// The first message with all the words that are searched for.
    pub found: Option<Event>,
}

/// The user's choices for the whole app. They are kept on this computer only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// What agents call the user. New conversations take a copy.
    pub user_name: Option<String>,
    /// Does Stop ask first (RUN-06)?
    pub confirm_stop: bool,
    pub look: StageLook,
    /// Is the 3D room drawn in the realistic look (STG-16)? Apart from `look`, because an older Hobha cannot open settings
    /// in which `look` has a word that it does not know.
    pub realistic: bool,
    pub quality: Quality,
    pub movement: Movement,
    pub room: RoomTheme,
    /// Does the camera of the 3D room go to whoever speaks (STG-09)?
    pub automatic_camera: bool,
    /// Are the words of the menu at the side seen (UI-08)? A small window does not ask this.
    pub menu_open: bool,
    /// Which model writes summaries (CTX-03). Without one, it is the cheapest that is in the conversation.
    pub summary_model: Option<ModelChoice>,
    /// Without one, agents cannot search the web (TOOL-10).
    pub web_search: Option<SearchService>,
    /// How loud Hobha is, from 0 to 100 (VOI-06).
    pub volume: u8,
    /// Apart from the volume, so that it is the same as before when the sound comes back.
    pub muted: bool,
    /// Are the sounds of a shot heard (VOI-13)?
    pub sound_effects: bool,
    /// One for all voices (VOI-06).
    pub voice_speed: Speed,
    /// Where recordings go (REC-02). Nothing for the folder `Hobha` in the user's videos.
    pub recordings: Option<String>,
    /// Where a stream goes (LIV-01). The key is not in here (SEC-01).
    pub stream: StreamChoices,
}

/// How the user streams. Nothing of it is secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamChoices {
    /// Of YouTube's server.
    pub address: Option<String>,
    /// There is a key in the keychain.
    pub has_key: bool,
    pub size: StreamSize,
    /// Everybody sees it about 10 seconds later, so that the holding screen can take back what was just said (LIV-07).
    pub delayed: bool,
}

impl Default for StreamChoices {
    fn default() -> StreamChoices {
        StreamChoices {
            address: None,
            has_key: false,
            size: StreamSize::default(),
            delayed: true,
        }
    }
}

/// How many lines the picture of a stream has (LIV-05).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StreamSize {
    #[default]
    P1080,
    /// For a slow connection.
    P720,
}

/// Who searches the web for the agents. The key is not in here (SEC-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum SearchService {
    Tavily,
    /// A server that the user runs.
    Searxng {
        address: String,
    },
}

/// One model of a saved provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelChoice {
    pub provider: Uuid,
    pub model: String,
}

/// How the stage looks (STG-08).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StageLook {
    /// The user has not chosen yet, so it depends on the computer.
    #[default]
    Usual,
    #[serde(rename = "3d")]
    Room,
    Flat,
}

/// How finely the 3D room is drawn (STG-07).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

/// How much moves on the stage (UI-07).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Movement {
    /// As the user's computer is set.
    #[default]
    System,
    Less,
}

/// The room around the table (STG-10).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoomTheme {
    #[default]
    Simple,
    LivingRoom,
    SciFi,
    Horror,
}

impl Default for AppSettings {
    fn default() -> AppSettings {
        AppSettings {
            user_name: None,
            confirm_stop: true,
            look: StageLook::default(),
            realistic: false,
            quality: Quality::default(),
            movement: Movement::default(),
            room: RoomTheme::default(),
            automatic_camera: false,
            menu_open: true,
            summary_model: None,
            web_search: None,
            volume: 80,
            muted: false,
            sound_effects: true,
            voice_speed: Speed::default(),
            recordings: None,
            stream: StreamChoices::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub id: SessionId,
    pub kind: SessionKind,
    /// Only for an after-talk.
    pub parent: Option<Parent>,
    pub topic: String,
    pub terms: String,
    /// What agents call the user. Without it they say "the user".
    pub user_name: Option<String>,
    pub settings: Settings,
    /// In seat order.
    pub agents: Vec<NewAgent>,
    /// The documents it uses, which are saved already.
    pub documents: Vec<Uuid>,
    pub at: DateTime<Utc>,
}

/// The conversation that an after-talk follows, and who its agent was there. In the after-talk that agent has a new
/// id, because it is another copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent {
    pub session: SessionId,
    pub agent: AgentId,
}

/// A copy of an agent's settings, so that editing the saved agent later changes nothing (AGT-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAgent {
    pub id: AgentId,
    pub role: Role,
    pub name: String,
    pub avatar: Avatar,
    pub system_prompt: String,
    pub provider: Option<Uuid>,
    pub model: String,
    pub thinking: Thinking,
    /// How many tokens it reads in one turn (CTX-04). `None` for the usual number.
    pub reads_at_most: Option<u32>,
    /// How it sounds. It stays the same, also if the creature gets another usual voice one day.
    pub voice: Voice,
    /// What it may do with tools at the start. A tool that is not in here is denied (TOOL-02).
    pub grants: Grants,
}

impl NewSession {
    /// The setup as it is after this event. What was saved at the beginning stays (AFT-07).
    pub fn take_in(&mut self, event: &EventPayload) {
        if let EventPayload::ModelChanged {
            agent,
            provider,
            model,
        } = event
        {
            for own in self.agents.iter_mut().filter(|own| own.id == *agent) {
                own.provider = Some(*provider);
                own.model.clone_from(model);
            }
        }
    }

    /// The event that begins the conversation's log.
    #[must_use]
    pub fn first_event(&self) -> Event {
        let participants = self.agents.iter().map(|agent| Participant {
            id: agent.id,
            role: agent.role,
        });
        Event {
            session: self.id,
            seq: Seq::FIRST,
            at: self.at,
            payload: EventPayload::SessionCreated {
                kind: self.kind,
                participants: participants.collect(),
            },
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The conversation, provider or agent, whichever was asked for.
    #[error("it does not exist")]
    NotFound,
    #[error("a conversation with this id already exists")]
    AlreadyExists,
    /// The rules in `hobha-domain` do not allow this event next.
    #[error("this event cannot come next: {0:?}")]
    Refused(ReplayError),
    #[error("the agent's provider does not exist")]
    UnknownProvider,
    #[error("one of the tools does not exist")]
    UnknownTool,
    #[error("another tool has this name")]
    NameTaken,
    #[error("one of the documents does not exist")]
    UnknownDocument,
    /// HIST-05.
    #[error("another conversation is already running")]
    AnotherIsRunning,
    #[error("the conversation is still running")]
    StillRunning,
    #[error("saved data cannot be read: {0}")]
    Damaged(#[from] serde_json::Error),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}
