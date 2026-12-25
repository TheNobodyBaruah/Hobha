//! Storage traits, Postgres queries and migrations.

mod managed;
mod postgres;
mod saved;
mod secrets;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hobha_domain::{
    AgentId, Avatar, Event, EventPayload, Participant, ReplayError, Role, Seq, Session, SessionId,
    SessionKind, SessionStatus, Settings,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use managed::{ManagedError, ManagedPostgres, PostgresHome};
pub use postgres::PgStore;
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

    async fn app_settings(&self) -> Result<AppSettings, StoreError>;

    async fn save_app_settings(&self, settings: &AppSettings) -> Result<(), StoreError>;
}

/// The user's choices for the whole app. They are kept on this computer only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// What agents call the user. New conversations take a copy.
    pub user_name: Option<String>,
    /// Does Stop ask first (RUN-06)?
    pub confirm_stop: bool,
}

impl Default for AppSettings {
    fn default() -> AppSettings {
        AppSettings {
            user_name: None,
            confirm_stop: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub id: SessionId,
    pub kind: SessionKind,
    /// For an after-talk, the conversation it follows.
    pub parent: Option<SessionId>,
    pub topic: String,
    pub terms: String,
    /// What agents call the user. Without it they say "the user".
    pub user_name: Option<String>,
    pub settings: Settings,
    /// In seat order.
    pub agents: Vec<NewAgent>,
    pub at: DateTime<Utc>,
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
}

impl NewSession {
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
    /// HIST-05.
    #[error("another conversation is already running")]
    AnotherIsRunning,
    #[error("saved data cannot be read: {0}")]
    Damaged(#[from] serde_json::Error),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}
