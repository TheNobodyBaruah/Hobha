//! Everything that can happen in a conversation (PRD section 5.3).
//!
//! The names and fields below are what the database stores for good. Add to them freely, but do not
//! rename or remove one once conversations have been saved with it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{AgentId, Role, Seq, SessionId, SessionKind, Setting};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Event {
    pub session: SessionId,
    pub seq: Seq,
    pub at: DateTime<Utc>,
    #[serde(flatten)]
    pub payload: EventPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// May appear in the thread and be read by agents.
    Public,
    /// Shown to the user, never to another agent.
    UserOnly,
    /// Never leaves the backend.
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    UserStopped,
    TimeLimit,
    TurnLimit,
    BudgetLimit,
    ModeratorEnded,
    NotEnoughSpeakers,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    User,
    Agent(AgentId),
}

/// An agent as the conversation begins. Its prompt and settings are saved elsewhere, not in events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Participant {
    pub id: AgentId,
    pub role: Role,
}

/// What a provider gave us of an agent's thinking (THK-01, THK-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Thought {
    Raw(String),
    Summary(String),
    NotAvailable,
    /// Data to send back to the same model unchanged. Not for reading.
    ProviderData(Value),
}

/// A page of a file, or a whole file without pages, that an agent named as `[number]` (CTX-05). The number is
/// the same for every agent and during the whole conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Source {
    pub number: u32,
    /// The name of the file.
    pub name: String,
    pub page: Option<u32>,
}

/// Why a turn ended without a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CancelReason {
    /// The conversation was stopped, or its time ran out.
    Stopped,
    /// The app closed or crashed. The agent gets its turn again.
    Interrupted,
    /// The model did not answer. The text is shown to the user (RUN-10).
    Failed(String),
}

/// A `turn` is named by the number of its `TurnStarted` event, and a `call` by the number of its
/// `ToolCallRequested` event.
///
/// Events with nothing to say are written `SessionStarted {}`, so that they still store an empty
/// payload: the database column does not allow a missing one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "payload")]
pub enum EventPayload {
    SessionCreated {
        kind: SessionKind,
        participants: Vec<Participant>,
    },
    SessionStarted {},
    SessionPaused {
        /// The app crashed while the conversation was running.
        interrupted: bool,
        /// Too many turns failed one after another (RUN-10).
        #[serde(default)]
        after_failures: bool,
        /// There is a cost limit, but the cost of a reply is not known (RUN-09).
        #[serde(default)]
        cost_unknown: bool,
    },
    SessionResumed {},
    SessionEnding {
        reason: EndReason,
    },
    SessionEnded {},
    TurnStarted {
        agent: AgentId,
    },
    /// The turn ended without a message. Every other turn ends with a message from its agent.
    TurnCancelled {
        agent: AgentId,
        turn: Seq,
        #[serde(default)]
        reason: Option<CancelReason>,
    },
    MessageCommitted {
        author: Author,
        /// The search index reads this field by name.
        text: String,
        /// The agent the user spoke to, who answers next (RUN-04).
        to: Option<AgentId>,
        /// The last event the speaker had read, when agents talk over each other (RUN-03).
        replying_to: Option<Seq>,
        cut_off: bool,
        /// The places in files that the text names. Empty in conversations from before M5.2.
        #[serde(default)]
        sources: Vec<Source>,
    },
    ThoughtRecorded {
        agent: AgentId,
        turn: Seq,
        thought: Thought,
    },
    ToolCallRequested {
        agent: AgentId,
        turn: Seq,
        tool: String,
        input: Value,
    },
    ToolApprovalDecided {
        agent: AgentId,
        call: Seq,
        approved: bool,
    },
    ToolCallFinished {
        agent: AgentId,
        call: Seq,
        output: String,
        failed: bool,
    },
    SummaryCreated {
        /// The last event the summary covers.
        up_to: Seq,
        text: String,
    },
    /// No summary could be made, so this agent goes on without its oldest messages (CTX-04).
    MessagesLeftOut {
        agent: AgentId,
        /// The last event that is left out.
        up_to: Seq,
        /// For the user.
        why: String,
    },
    UsageRecorded {
        /// `None` for work done for nobody in particular, such as a summary.
        agent: Option<AgentId>,
        model: String,
        /// Everything the model read, with the two parts below.
        input_tokens: u64,
        /// What the service still had from an earlier request. 0 in conversations from before M3.4.
        #[serde(default)]
        cached_input_tokens: u64,
        /// What the service keeps for the next one.
        #[serde(default)]
        stored_input_tokens: u64,
        output_tokens: u64,
        /// Millionths of a US dollar. `None` when the price is not known.
        cost_micros: Option<u64>,
    },
    ShotFired {
        shooter: AgentId,
        target: AgentId,
        reason: String,
    },
    TimeWarning {
        seconds_left: u32,
    },
    SettingChanged(Setting),
    /// The user chose who speaks next (RUN-02).
    SpeakerPicked {
        agent: AgentId,
    },
}

impl EventPayload {
    /// Who may see this event. It is worked out here, never chosen by the caller, so that a thought
    /// cannot be made public by mistake.
    #[must_use]
    pub fn visibility(&self) -> Visibility {
        use EventPayload as E;
        match self {
            E::MessageCommitted { .. }
            | E::ShotFired { .. }
            | E::TimeWarning { .. }
            | E::SummaryCreated { .. } => Visibility::Public,

            E::ThoughtRecorded {
                thought: Thought::ProviderData(_),
                ..
            } => Visibility::Internal,

            E::ThoughtRecorded { .. }
            | E::SessionCreated { .. }
            | E::SessionStarted {}
            | E::SessionPaused { .. }
            | E::SessionResumed {}
            | E::SessionEnding { .. }
            | E::SessionEnded {}
            | E::TurnStarted { .. }
            | E::TurnCancelled { .. }
            | E::ToolCallRequested { .. }
            | E::ToolApprovalDecided { .. }
            | E::ToolCallFinished { .. }
            | E::MessagesLeftOut { .. }
            | E::UsageRecorded { .. }
            | E::SpeakerPicked { .. }
            | E::SettingChanged(_) => Visibility::UserOnly,
        }
    }

    /// The agent this event is about, if there is one.
    #[must_use]
    pub fn agent(&self) -> Option<AgentId> {
        use EventPayload as E;
        match self {
            E::TurnStarted { agent }
            | E::TurnCancelled { agent, .. }
            | E::ThoughtRecorded { agent, .. }
            | E::ToolCallRequested { agent, .. }
            | E::ToolApprovalDecided { agent, .. }
            | E::ToolCallFinished { agent, .. }
            | E::MessagesLeftOut { agent, .. }
            | E::SpeakerPicked { agent }
            | E::MessageCommitted {
                author: Author::Agent(agent),
                ..
            }
            | E::ShotFired { shooter: agent, .. } => Some(*agent),

            E::UsageRecorded { agent, .. } => *agent,

            E::MessageCommitted {
                author: Author::User,
                ..
            }
            | E::SessionCreated { .. }
            | E::SessionStarted {}
            | E::SessionPaused { .. }
            | E::SessionResumed {}
            | E::SessionEnding { .. }
            | E::SessionEnded {}
            | E::SummaryCreated { .. }
            | E::TimeWarning { .. }
            | E::SettingChanged(_) => None,
        }
    }
}
