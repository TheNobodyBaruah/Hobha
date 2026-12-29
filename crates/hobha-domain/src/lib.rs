//! Ids, events, agent states and elimination rules, with no I/O.
//!
//! Nothing here reads the clock, makes random ids or talks to a database. The caller passes those
//! in, so every rule can be tested directly.

mod avatar;
mod event;
mod grants;
mod ids;
mod progress;
mod seat;
mod session;
mod settings;
mod shot;
mod status;
mod voice;

pub use avatar::Avatar;
pub use event::{
    Author, CancelReason, DecidedBy, EndReason, Event, EventPayload, Participant, Source, Thought,
    Visibility, WhyNoTools, was_told_the_rest,
};
pub use grants::{GrantMode, Grants, grants_after};
pub use ids::{AgentId, Seq, SessionId};
pub use progress::{FloorDecision, Progress, interruption};
pub use seat::{AgentState, Reading, Role, Seat, enough_speakers};
pub use session::{AftertalkRefused, ReplayError, Session};
pub use settings::{
    FloorPolicy, MAX_AGENTS, Setting, Settings, SetupRefused, Thinking, TimeLimit,
    check_agent_name, check_setup, model_name, one_line,
};
pub use shot::{ShotRefused, ShotRules, check_shot, check_user_shot, may_fire};
pub use status::{
    Control, ControlRefused, Outcome, SessionKind, SessionStatus, UNFINISHED, after_restart,
    control,
};
pub use voice::{Speed, Voice};
