//! The rules for firing the Energy Blaster (PRD section 7.9).

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AgentId, AgentState, Seat, Session, SessionStatus};

/// The user's choices for one conversation (ELM-01, ELM-11, ELM-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct ShotRules {
    /// May agents fire at each other?
    pub enabled: bool,
    /// May the user fire at agents? The two limits below are not about this.
    pub user_may_fire: bool,
    /// How many rounds must be complete before an agent may fire.
    pub rounds_without_shots: u32,
    /// `None` for no maximum.
    pub max_shots: Option<u32>,
}

impl Default for ShotRules {
    fn default() -> ShotRules {
        ShotRules {
            enabled: false,
            user_may_fire: false,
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

impl ShotRefused {
    /// The text the agent is given when its shot has no effect (ELM-03).
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            ShotRefused::RuleOff => "Removing agents is not part of this conversation.",
            ShotRefused::NotRunning => "The conversation is not running.",
            ShotRefused::TooEarly => "It is too early to remove anyone.",
            ShotRefused::NoShotsLeft => "No more agents may be removed from this conversation.",
            ShotRefused::SelfTarget => "You cannot remove yourself.",
            ShotRefused::ShooterCannotFire => "You cannot remove anyone.",
            ShotRefused::TargetNotAvailable => "There is no agent with this name to remove.",
        }
    }
}

impl fmt::Display for ShotRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.words())
    }
}

/// Could this agent hit anybody now? Only then is it told that it can (ELM-02).
pub fn may_fire(
    session: &Session,
    rules: &ShotRules,
    rounds_completed: u32,
    shooter: AgentId,
) -> Result<(), ShotRefused> {
    if !rules.enabled {
        return Err(ShotRefused::RuleOff);
    }
    if session.status != SessionStatus::Running {
        return Err(ShotRefused::NotRunning);
    }
    if !session.seat(shooter).is_some_and(Seat::in_the_game) {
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
    let mut others = session.seats.iter().filter(|seat| seat.id != shooter);
    if !others.any(Seat::in_the_game) {
        return Err(ShotRefused::TargetNotAvailable);
    }
    Ok(())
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
    may_fire(session, rules, rounds_completed, shooter)?;
    if shooter == target {
        return Err(ShotRefused::SelfTarget);
    }
    if !session.seat(target).is_some_and(Seat::in_the_game) {
        return Err(ShotRefused::TargetNotAvailable);
    }
    Ok(())
}

/// May the user fire at this agent now (ELM-14)? Changes nothing.
pub fn check_user_shot(
    session: &Session,
    rules: &ShotRules,
    target: AgentId,
) -> Result<(), ShotRefused> {
    if !rules.user_may_fire {
        return Err(ShotRefused::RuleOff);
    }
    if session.status != SessionStatus::Running {
        return Err(ShotRefused::NotRunning);
    }
    if !session.seat(target).is_some_and(Seat::in_the_game) {
        return Err(ShotRefused::TargetNotAvailable);
    }
    Ok(())
}

/// Each shot of an agent silences exactly one, so the silenced agents are the count. Those of the user are not in it.
fn shots_fired(session: &Session) -> u32 {
    let silenced = |seat: &&Seat| seat.state == AgentState::Silenced;
    session.seats.iter().filter(silenced).map(|_| 1).sum()
}
