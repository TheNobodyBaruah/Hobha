//! What a refused request is answered with.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use hobha_domain::{AgentId, SetupRefused};
use hobha_orchestrator::Refused;
use hobha_store::StoreError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Problem {
    pub reason: Reason,
    /// For people to read. Programs use `reason`.
    pub message: String,
    /// The agent it is about, if there is one.
    pub agent: Option<AgentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    WrongToken,
    WrongOrigin,
    NotFound,
    InvalidRequest,
    /// Something went wrong inside Hobha, most likely with the database.
    Failed,
    /// The app is closing.
    Closing,
    NotStarted,
    AlreadyStarted,
    Over,
    AftertalkNeverEnds,
    NotInAftertalk,
    NotOver,
    NothingToTell,
    AnotherIsRunning,
    /// A running conversation cannot be deleted.
    StillRunning,
    UserIsObserving,
    EmptyMessage,
    UserMayNotFire,
    Paused,
    AgentIsOut,
    AgentCannotAnswer,
    /// Nobody waits for this answer about a tool any more.
    NotAsked,
    UnknownAgent,
    UnknownTool,
    /// It cannot be saved with an agent.
    DangerousTool,
    LimitReached,
    /// So a cost limit would not work.
    PriceNotKnown,
    NoProvider,
    AlreadyOpen,
    Halted,
    /// A provider needs a name.
    NoLabel,
    BadAddress,
    NotEncrypted,
    BadKey,
    UnknownProvider,
    /// Hobha cannot read this file. The message says why.
    Unreadable,
    TooLarge,
    UnknownDocument,
    /// Another program holds a file that should be deleted.
    FilesInUse,
    /// The user has not confirmed the command or the address of this MCP server.
    NotConfirmed,
    /// What was confirmed is not what is saved now.
    NotTheSame,
    /// An MCP server did not start or did not answer. The message says why.
    ServerFailed,
    /// These are not the words that the user saw.
    ToolChanged,
    BadProgram,
    BadVariable,
    BadParameter,
    BadHeader,
    NameTaken,
    /// They were not downloaded yet.
    NoVoices,
    /// A voice did not speak. The message says why.
    VoiceFailed,
    /// Nothing can be heard, because the user chose that.
    Muted,
    /// A conversation speaks, and two voices are never heard at once.
    SomebodySpeaks,
    /// Not on this system.
    CannotRecord,
    /// The system wants the user to allow it first (REC-04).
    MayNotRecord,
    /// The recording could not begin. The message says why.
    RecordingFailed,
    /// There is one recording at a time.
    AlreadyRecording,
    /// The conversation is being recorded, or its video is not finished yet.
    StillRecording,
    /// The page has covered the recording since then, so it has to look again at what it shows (LIV-06).
    CoveredSince,
    /// The user has asked for the holding screen again since then (LIV-07).
    HeldSince,
    /// The holding screen is on, and only "Come back" may end it (LIV-07).
    StillHeld,
    /// There is no stream key yet (LIV-01).
    NoStreamKey,
    /// The user has not looked in YouTube Studio first (LIV-03).
    NotLooked,
    /// There is one stream at a time, and one conversation in it.
    AlreadyLive,
    /// The computer's keychain did not do what it was asked.
    Keychain,
    /// The setup is not possible. The reason is written directly, such as `"same_name"`.
    #[serde(untagged)]
    Setup(SetupRefused),
}

impl Problem {
    pub fn new(reason: Reason, message: &str) -> Problem {
        Problem {
            reason,
            message: message.to_owned(),
            agent: None,
        }
    }

    /// What was sent is not repeated, because it may hold something private.
    pub fn invalid() -> Problem {
        Problem::new(
            Reason::InvalidRequest,
            "The request is not written correctly.",
        )
    }

    pub fn unknown_tool() -> Problem {
        Problem::new(
            Reason::UnknownTool,
            "One of the tools does not exist in this version of Hobha.",
        )
    }

    fn status(&self) -> StatusCode {
        match self.reason {
            Reason::WrongToken => StatusCode::UNAUTHORIZED,
            Reason::WrongOrigin => StatusCode::FORBIDDEN,
            Reason::NotFound => StatusCode::NOT_FOUND,
            Reason::InvalidRequest => StatusCode::BAD_REQUEST,
            Reason::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Reason::Failed | Reason::Keychain => StatusCode::INTERNAL_SERVER_ERROR,
            Reason::Closing => StatusCode::SERVICE_UNAVAILABLE,
            // Every rule of a conversation (PRD section 10).
            _ => StatusCode::CONFLICT,
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.status(), Json(self)).into_response()
    }
}

impl From<StoreError> for Problem {
    fn from(error: StoreError) -> Problem {
        match error {
            StoreError::NotFound => {
                return Problem::new(
                    Reason::NotFound,
                    "This does not exist. Maybe it was deleted.",
                );
            }
            StoreError::UnknownProvider => {
                return Problem::new(
                    Reason::UnknownProvider,
                    "The provider of one of the agents was deleted. Choose another one.",
                );
            }
            StoreError::UnknownDocument => {
                return Problem::new(
                    Reason::UnknownDocument,
                    "One of the files is not in Hobha any more. Add it again.",
                );
            }
            StoreError::UnknownTool => return Problem::unknown_tool(),
            StoreError::NameTaken => {
                return Problem::new(
                    Reason::NameTaken,
                    "Another tool has this name, or had it before you deleted it. Choose another one.",
                );
            }
            StoreError::StillRunning => {
                return Problem::new(
                    Reason::StillRunning,
                    "This conversation is still running. Stop it before you delete it.",
                );
            }
            _ => {}
        }
        // The details are for developers, and stay out of the answer.
        eprintln!("The local API could not use the database: {error}");
        Problem::new(
            Reason::Failed,
            "Something went wrong with the database. What was saved before is safe.",
        )
    }
}

impl From<SetupRefused> for Problem {
    fn from(refused: SetupRefused) -> Problem {
        Problem::new(Reason::Setup(refused), &refused.to_string())
    }
}

impl From<Refused> for Problem {
    fn from(refused: Refused) -> Problem {
        let reason = match refused {
            Refused::Store(error) => return error.into(),
            Refused::NotStarted => Reason::NotStarted,
            Refused::AlreadyStarted => Reason::AlreadyStarted,
            Refused::Over => Reason::Over,
            Refused::AftertalkNeverEnds => Reason::AftertalkNeverEnds,
            Refused::NotInAftertalk => Reason::NotInAftertalk,
            Refused::NotOver => Reason::NotOver,
            Refused::NothingToTell => Reason::NothingToTell,
            Refused::AnotherIsRunning => Reason::AnotherIsRunning,
            Refused::UserIsObserving => Reason::UserIsObserving,
            Refused::EmptyMessage => Reason::EmptyMessage,
            Refused::AgentCannotAnswer => Reason::AgentCannotAnswer,
            Refused::UserMayNotFire => Reason::UserMayNotFire,
            Refused::Paused => Reason::Paused,
            Refused::AgentIsOut => Reason::AgentIsOut,
            Refused::NotAsked => Reason::NotAsked,
            Refused::UnknownAgent => Reason::UnknownAgent,
            Refused::UnknownTool => Reason::UnknownTool,
            Refused::LimitReached => Reason::LimitReached,
            Refused::Setup(why) => Reason::Setup(why),
            Refused::PriceNotKnown { .. } | Refused::CostNotKnown => Reason::PriceNotKnown,
            Refused::NoProvider(_) => Reason::NoProvider,
            Refused::AlreadyOpen => Reason::AlreadyOpen,
            Refused::Halted => Reason::Halted,
        };
        let agent = match refused {
            Refused::NoProvider(agent) => Some(agent),
            Refused::PriceNotKnown { agent, .. } => agent,
            _ => None,
        };
        Problem {
            agent,
            ..Problem::new(reason, &refused.to_string())
        }
    }
}
