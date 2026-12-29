//! Everything that can happen in a conversation (PRD section 5.3).
//!
//! The names and fields below are what the database stores for good. Add to them freely, but do not
//! rename or remove one once conversations have been saved with it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::{AgentId, GrantMode, Role, Seq, SessionId, SessionKind, Setting};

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
    /// The agent fired without a word (ELM-04). The shot comes next.
    Fired,
    /// The model did not answer. The text is shown to the user (RUN-10).
    Failed(String),
}

/// Who or what answered the question whether a tool may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    User,
    /// The user did not answer for a while, which counts as a no.
    NoAnswer,
    /// The time of the conversation was up, which counts as a no.
    TimeUp,
    /// The user changed what the agent may do with this tool.
    NewGrant,
}

/// Why an agent takes part without its tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WhyNoTools {
    /// The model does not know how to use tools.
    ModelCannot,
    /// The agent reads too little at once.
    NoRoom,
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
        /// The tools that the model is told about in this turn. Empty in conversations from before M5.3.
        #[serde(default)]
        tools: Vec<String>,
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
        /// Always empty. It was meant for agents that talk over each other, which they never do (RUN-03).
        replying_to: Option<Seq>,
        cut_off: bool,
        /// For how many milliseconds it was spoken aloud, for a replay (HIST-06). 0 if it was only written.
        #[serde(default)]
        spoken_ms: u32,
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
        /// Whatever the model wrote, so there may be no such tool.
        tool: String,
        input: Value,
        /// The model's own name for this call.
        id: String,
        /// Calls with the same number were asked for together. A turn begins with 0.
        step: u32,
        /// What the agent said before it asked. Only in the first call of a step.
        said: String,
        /// It had to answer, so this was refused without another word. The model is not shown it again.
        too_late: bool,
    },
    /// The user has to decide about this call.
    ToolApprovalAsked {
        agent: AgentId,
        call: Seq,
    },
    ToolApprovalDecided {
        agent: AgentId,
        call: Seq,
        approved: bool,
        by: DecidedBy,
    },
    /// Every call gets exactly one of these, unless its turn is cancelled.
    ToolCallFinished {
        agent: AgentId,
        call: Seq,
        /// What the agent reads. It can be shorter than what the tool gave.
        output: String,
        failed: bool,
        /// The tool was not used at all, and `output` says why.
        refused: bool,
        /// The places in files that `output` shows, so that the agent can name them (CTX-05).
        sources: Vec<Source>,
    },
    /// The user changed what an agent may do with a tool (TOOL-02).
    GrantChanged {
        agent: AgentId,
        tool: String,
        mode: GrantMode,
    },
    /// The agent goes on without tools, although it may use some.
    ToolsLeftOut {
        agent: AgentId,
        why: WhyNoTools,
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
        /// The user pays no price for it (ELM-14).
        #[serde(with = "shooter")]
        #[ts(type = "AgentId | \"user\"")]
        shooter: Author,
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
    /// In an after-talk: from here on another model answers for the agent (AFT-07). The conversation before it and
    /// the saved agent keep theirs.
    ModelChanged {
        agent: AgentId,
        provider: Uuid,
        model: String,
    },
    /// In an after-talk with an agent that was shot: from here on it also knows the reason, and what was said
    /// after that (AFT-06).
    ToldTheRest {},
}

/// How a shooter is saved: an agent as its bare id, as in all conversations from before M6.5, and the user as `"user"`.
mod shooter {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use uuid::Uuid;

    use super::{AgentId, Author};

    const USER: &str = "user";

    pub fn serialize<S: Serializer>(shooter: &Author, to: S) -> Result<S::Ok, S::Error> {
        match shooter {
            Author::User => to.serialize_str(USER),
            Author::Agent(agent) => agent.serialize(to),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Author, D::Error> {
        let text = String::deserialize(from)?;
        if text == USER {
            return Ok(Author::User);
        }
        let id = Uuid::parse_str(&text).map_err(D::Error::custom)?;
        Ok(Author::Agent(AgentId(id)))
    }
}

/// AFT-06. `events` are those of an after-talk.
#[must_use]
pub fn was_told_the_rest(events: &[Event]) -> bool {
    let mut events = events.iter();
    events.any(|event| event.payload == EventPayload::ToldTheRest {})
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
            | E::ToolApprovalAsked { .. }
            | E::ToolApprovalDecided { .. }
            | E::ToolCallFinished { .. }
            | E::GrantChanged { .. }
            | E::ToolsLeftOut { .. }
            | E::MessagesLeftOut { .. }
            | E::UsageRecorded { .. }
            | E::SpeakerPicked { .. }
            | E::ModelChanged { .. }
            | E::ToldTheRest {}
            | E::SettingChanged(_) => Visibility::UserOnly,
        }
    }

    /// The agent this event is about, if there is one.
    #[must_use]
    pub fn agent(&self) -> Option<AgentId> {
        use EventPayload as E;
        match self {
            E::TurnStarted { agent, .. }
            | E::TurnCancelled { agent, .. }
            | E::ThoughtRecorded { agent, .. }
            | E::ToolCallRequested { agent, .. }
            | E::ToolApprovalAsked { agent, .. }
            | E::ToolApprovalDecided { agent, .. }
            | E::ToolCallFinished { agent, .. }
            | E::GrantChanged { agent, .. }
            | E::ModelChanged { agent, .. }
            | E::ToolsLeftOut { agent, .. }
            | E::MessagesLeftOut { agent, .. }
            | E::SpeakerPicked { agent }
            | E::MessageCommitted {
                author: Author::Agent(agent),
                ..
            }
            | E::ShotFired {
                shooter: Author::Agent(agent),
                ..
            } => Some(*agent),

            E::UsageRecorded { agent, .. } => *agent,

            E::MessageCommitted {
                author: Author::User,
                ..
            }
            | E::ShotFired {
                shooter: Author::User,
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
            | E::ToldTheRest {}
            | E::SettingChanged(_) => None,
        }
    }
}
