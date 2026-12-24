//! The rules for firing the Energy Blaster (PRD section 7.9).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{AgentId, AgentState, Seat, Session, SessionStatus};

/// The user's choices for one conversation (ELM-01, ELM-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotRules {
    pub enabled: bool,
    /// How many rounds must be complete before anyone may fire.
    pub rounds_without_shots: u32,
    pub max_shots: Option<u32>,
}

impl Default for ShotRules {
    fn default() -> ShotRules {
        ShotRules {
            enabled: false,
            rounds_without_shots: 2,
            max_shots: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotRefused {
    RuleOff,
    NotRunning,
    TooEarly,
    NoShotsLeft,
    SelfTarget,
    ShooterCannotFire,
    TargetNotAvailable,
}

/// The text the agent is given when its shot has no effect (ELM-03).
impl fmt::Display for ShotRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ShotRefused::RuleOff => "Removing agents is not part of this conversation.",
            ShotRefused::NotRunning => "The conversation is not running.",
            ShotRefused::TooEarly => "It is too early to remove anyone.",
            ShotRefused::NoShotsLeft => "No more agents may be removed from this conversation.",
            ShotRefused::SelfTarget => "You cannot remove yourself.",
            ShotRefused::ShooterCannotFire => "You cannot remove anyone.",
            ShotRefused::TargetNotAvailable => "That agent cannot be removed.",
        })
    }
}

/// Is this shot allowed? Changes nothing.
///
/// If it is, save a `ShotFired` event and then give it to [`Session::apply`], which changes both
/// agents at once (ELM-04). Checking first means nothing changes unless the event was saved.
pub fn check_shot(
    session: &Session,
    rules: &ShotRules,
    rounds_completed: u32,
    shooter: AgentId,
    target: AgentId,
) -> Result<(), ShotRefused> {
    if !rules.enabled {
        return Err(ShotRefused::RuleOff);
    }
    if session.status != SessionStatus::Running {
        return Err(ShotRefused::NotRunning);
    }
    if shooter == target {
        return Err(ShotRefused::SelfTarget);
    }
    let in_the_game = |agent| session.seat(agent).is_some_and(Seat::in_the_game);
    if !in_the_game(shooter) {
        return Err(ShotRefused::ShooterCannotFire);
    }
    if rounds_completed < rules.rounds_without_shots {
        return Err(ShotRefused::TooEarly);
    }
    if rules
        .max_shots
        .is_some_and(|max| shots_fired(session) >= max)
    {
        return Err(ShotRefused::NoShotsLeft);
    }
    if !in_the_game(target) {
        return Err(ShotRefused::TargetNotAvailable);
    }
    Ok(())
}

/// Each shot silences exactly one agent, so the silenced agents are the count.
fn shots_fired(session: &Session) -> u32 {
    let silenced = |seat: &&Seat| seat.state == AgentState::Silenced;
    session.seats.iter().filter(silenced).map(|_| 1).sum()
}
