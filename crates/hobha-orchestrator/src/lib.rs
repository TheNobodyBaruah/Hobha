//! The session actor, floor policies, timer and after-talks.
//!
//! One task, the *session actor*, owns each running conversation (decision D6). Nothing else saves
//! its events, so there is one place that decides what happens first. The rest of Hobha talks to it
//! through a [`Conversation`].

mod actor;
mod aloud;
mod attempts;
mod calls;
mod conversation;
mod early;
mod known;
mod log;
mod prepare;
mod room;
mod shots;
mod speaking;
mod turn;

use chrono::{DateTime, Utc};
use hobha_domain::{AftertalkRefused, AgentId, ControlRefused, Event, Seq, SetupRefused};
use hobha_store::StoreError;

pub use conversation::{
    Chair, Connect, Conversation, Files, LIVE_UPDATES, NoFiles, Parts, Providers, Sound, Tools,
    Voices, WithoutSound, WithoutTools, WithoutVoices, checked, create, create_aftertalk, recover,
    recover_one,
};

pub use log::read_before;
pub use shots::FIRE_AT;

/// Tells the time. Tests use one they control.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// The computer's own clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// What is sent to the screen while a conversation runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Live {
    /// Something that has been saved.
    Event(Event),
    /// The next words of the message being written. The whole text follows in an event.
    Text {
        agent: AgentId,
        turn: Seq,
        text: String,
    },
    /// The next words of a message that is spoken aloud. Their voice begins now (VOI-08).
    Sentence {
        agent: AgentId,
        turn: Seq,
        text: String,
        /// From 0 to 100, 20 numbers for each second (VOI-03). Empty if nothing of it is spoken, such as code.
        loudness: Vec<u8>,
        /// Words that the voice cannot say (VOI-12).
        unspoken: Vec<String>,
    },
    /// The voice does not work, so the rest of this turn is only written (VOI-07).
    VoiceFailed {
        agent: AgentId,
        turn: Seq,
        /// For the user.
        why: String,
    },
    /// The same as `Text` for the agent's thinking. Only for the user (THK-03).
    Thought {
        agent: AgentId,
        turn: Seq,
        text: String,
    },
    /// The model failed and will be asked again after this many seconds. Forget what it has said and
    /// thought in this turn (RUN-10).
    Retrying {
        agent: AgentId,
        turn: Seq,
        seconds: u64,
        /// It only has to wait for its turn at the provider, so nothing is wrong (RUN-11).
        rate_limit: bool,
        why: String,
    },
    /// Nobody speaks until the user picks an agent or writes to one. If only one agent is left, any
    /// message will do. It is sent again every few seconds
    /// while that lasts, so a screen that is opened meanwhile learns it too.
    WaitingForUser,
    /// The older part of the conversation has become too long, and a model writes a summary of it (CTX-03).
    WritingSummary,
    /// Something could not be saved, so the conversation stopped working. What was saved is safe, and
    /// it can be continued after [`recover`].
    Halted { why: String },
}

/// Why a request had no effect.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("the conversation has not started")]
    NotStarted,
    #[error("the conversation has already started")]
    AlreadyStarted,
    #[error("the conversation is over")]
    Over,
    #[error("an after-talk cannot be ended")]
    AftertalkNeverEnds,
    /// An after-talk is with the user and one agent, and never ends. So it has no limits, and nobody is picked.
    #[error("this is not possible in an after-talk")]
    NotInAftertalk,
    #[error("the conversation is not over yet")]
    NotOver,
    /// The agent has heard everything, or was told it already.
    #[error("there is nothing that this agent does not know")]
    NothingToTell,
    #[error("another conversation is already running")]
    AnotherIsRunning,
    #[error("switch to taking part before writing")]
    UserIsObserving,
    #[error("the message is empty")]
    EmptyMessage,
    #[error("that agent cannot answer")]
    AgentCannotAnswer,
    /// The setup does not allow it (ELM-14).
    #[error("in this conversation you cannot fire at agents")]
    UserMayNotFire,
    #[error("the conversation is paused. Continue it first")]
    Paused,
    /// It was shot, or has fired, or is the moderator.
    #[error("nobody can fire at that agent any more")]
    AgentIsOut,
    /// There is no open question about this call. Maybe it was answered already, or the time for it was over.
    #[error("nobody is waiting for this answer any more")]
    NotAsked,
    #[error("there is no such agent in this conversation")]
    UnknownAgent,
    #[error("there is no tool with this name")]
    UnknownTool,
    /// The limit would already have been reached.
    #[error("that limit has already been reached. Choose a higher or later one")]
    LimitReached,
    /// A cost limit would not count what this model says (RUN-09).
    #[error(
        "the price of {model} is not known, so a cost limit would not work. Leave out the limit, or use a \
         model whose price Hobha knows"
    )]
    PriceNotKnown {
        /// `None` for the model that writes summaries.
        agent: Option<AgentId>,
        model: String,
    },
    #[error("the cost of an earlier reply is not known, so a cost limit would not work")]
    CostNotKnown,
    #[error("{0}")]
    Setup(SetupRefused),
    /// The app does not know how to reach this agent's model.
    #[error(
        "the model of one of the agents cannot be reached. Look at its provider and key in Settings"
    )]
    NoProvider(AgentId),
    /// It is running, but not here. After a crash, call [`recover`] first.
    #[error("the conversation is already open")]
    AlreadyOpen,
    /// The conversation could not be saved, so it has been halted.
    #[error("the conversation halted, because something could not be saved")]
    Halted,
    #[error(transparent)]
    Store(StoreError),
}

impl From<ControlRefused> for Refused {
    fn from(refused: ControlRefused) -> Refused {
        match refused {
            ControlRefused::NotStarted => Refused::NotStarted,
            ControlRefused::AlreadyStarted => Refused::AlreadyStarted,
            ControlRefused::Over => Refused::Over,
            ControlRefused::AftertalkNeverEnds => Refused::AftertalkNeverEnds,
        }
    }
}

impl From<AftertalkRefused> for Refused {
    fn from(refused: AftertalkRefused) -> Refused {
        match refused {
            AftertalkRefused::ConversationNotOver => Refused::NotOver,
            AftertalkRefused::NotAConversation => Refused::NotInAftertalk,
            AftertalkRefused::UnknownAgent => Refused::UnknownAgent,
        }
    }
}

impl From<StoreError> for Refused {
    fn from(error: StoreError) -> Refused {
        match error {
            StoreError::AnotherIsRunning => Refused::AnotherIsRunning,
            other => Refused::Store(other),
        }
    }
}
