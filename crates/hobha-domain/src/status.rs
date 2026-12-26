//! The states of a conversation and the only ways to move between them (PRD section 5.1).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::EventPayload;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Conversation,
    /// A private chat with one agent after a conversation. It never ends, so that it can always be
    /// continued (AFT-05).
    Aftertalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Draft,
    Running,
    Paused,
    Ending,
    Ended,
}

/// A conversation in one of these states has an actor. When the app starts, it means that a crash left it
/// behind.
pub const UNFINISHED: [SessionStatus; 2] = [SessionStatus::Running, SessionStatus::Ending];

/// What the user, or a limit, asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Start,
    Pause,
    Resume,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Save the matching event.
    Change,
    /// Nothing to do. Pressing Stop twice is not an error (PRD section 10).
    AlreadyThere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlRefused {
    NotStarted,
    AlreadyStarted,
    /// It is `ending` or `ended`, which is final.
    Over,
    AftertalkNeverEnds,
}

/// Decides what a request does to a conversation in the given state.
pub fn control(
    kind: SessionKind,
    status: SessionStatus,
    request: Control,
) -> Result<Outcome, ControlRefused> {
    use Outcome::{AlreadyThere, Change};
    use SessionStatus::{Draft, Ended, Ending, Paused, Running};

    if kind == SessionKind::Aftertalk && request == Control::End {
        return Err(ControlRefused::AftertalkNeverEnds);
    }
    match (status, request) {
        (Draft, Control::Start) => Ok(Change),
        (Draft, _) => Err(ControlRefused::NotStarted),

        (Running, Control::Pause | Control::End) => Ok(Change),
        (Running, Control::Start | Control::Resume) => Ok(AlreadyThere),

        (Paused, Control::Resume | Control::End) => Ok(Change),
        (Paused, Control::Pause) => Ok(AlreadyThere),
        (Paused, Control::Start) => Err(ControlRefused::AlreadyStarted),

        (Ending | Ended, Control::End) => Ok(AlreadyThere),
        (Ending | Ended, _) => Err(ControlRefused::Over),
    }
}

/// What to save for a conversation found in this state when the app starts, in case the app
/// crashed. `None` means it needs nothing.
#[must_use]
pub fn after_restart(status: SessionStatus) -> Option<EventPayload> {
    match status {
        SessionStatus::Running => Some(EventPayload::SessionPaused {
            interrupted: true,
            after_failures: false,
            cost_unknown: false,
        }),
        SessionStatus::Ending => Some(EventPayload::SessionEnded {}),
        SessionStatus::Draft | SessionStatus::Paused | SessionStatus::Ended => None,
    }
}
