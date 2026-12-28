//! The agents at the table and what each may do (PRD section 5.2).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AgentId, Author, Event, EventPayload, Seq, Setting, Thought, Visibility};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Active,
    /// Fired a shot: listens to the end, but never speaks again.
    Silenced,
    /// Was shot: hears nothing after the shot.
    Eliminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Speaker,
    Moderator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub id: AgentId,
    pub role: Role,
    pub state: AgentState,
    /// The shot that changed `state`. `None` while the agent is active.
    pub state_seq: Option<Seq>,
}

/// What one agent gets to read of one event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading<'a> {
    Nothing,
    All(&'a EventPayload),
    /// For the agent that was shot: who did it, but not why.
    ShotWithoutReason {
        shooter: Author,
        target: AgentId,
    },
}

impl Seat {
    #[must_use]
    pub fn new(id: AgentId, role: Role) -> Seat {
        Seat {
            id,
            role,
            state: AgentState::Active,
            state_seq: None,
        }
    }

    /// May this agent take a turn and use tools?
    #[must_use]
    pub fn can_speak(&self) -> bool {
        self.state == AgentState::Active
    }

    /// May this agent fire, or be fired at? A moderator may do neither (AGT-06).
    #[must_use]
    pub fn in_the_game(&self) -> bool {
        self.role == Role::Speaker && self.state == AgentState::Active
    }

    /// What this agent, and the model that speaks for it, may be given of `event`. Everything in a prompt
    /// comes from here, so no other agent can ever be given a thought (THK-03).
    #[must_use]
    pub fn read<'a>(&self, event: &'a Event) -> Reading<'a> {
        let still_listening = match self.state {
            AgentState::Active | AgentState::Silenced => true,
            AgentState::Eliminated => self.state_seq.is_some_and(|shot| event.seq <= shot),
        };
        if !still_listening {
            return Reading::Nothing;
        }
        match &event.payload {
            EventPayload::ShotFired {
                shooter, target, ..
            } if *target == self.id => Reading::ShotWithoutReason {
                shooter: *shooter,
                target: *target,
            },
            // Its own turns, what its own tools gave, and the data that its own model needs back unchanged
            // (THK-04). What another agent's tools gave stays with that agent.
            payload @ (EventPayload::TurnStarted { agent, .. }
            | EventPayload::TurnCancelled { agent, .. }
            | EventPayload::ToolCallRequested { agent, .. }
            | EventPayload::ToolCallFinished { agent, .. }
            | EventPayload::ThoughtRecorded {
                agent,
                thought: Thought::ProviderData(_),
                ..
            }) if *agent == self.id => Reading::All(payload),
            // Every agent is told about these two.
            payload @ EventPayload::SettingChanged(
                Setting::TimeLimit(_) | Setting::UserTakesPart(_),
            ) => Reading::All(payload),
            payload if payload.visibility() == Visibility::Public => Reading::All(payload),
            _ => Reading::Nothing,
        }
    }

    /// What an agent that was shot learns of `event` when the user lets it read what happened next (AFT-06). It
    /// begins with the shot, now with the reason, and goes to the end. For everybody else there is no rest.
    #[must_use]
    pub fn read_the_rest<'a>(&self, event: &'a Event) -> Reading<'a> {
        let is_later = match (self.state, self.state_seq) {
            (AgentState::Eliminated, Some(shot)) => event.seq >= shot,
            _ => false,
        };
        match &event.payload {
            _ if !is_later => Reading::Nothing,
            // It is about messages that come here as well.
            EventPayload::SummaryCreated { .. } => Reading::Nothing,
            payload @ EventPayload::SessionEnded {} => Reading::All(payload),
            payload if payload.visibility() == Visibility::Public => Reading::All(payload),
            _ => Reading::Nothing,
        }
    }
}

/// ELM-09: can the conversation go on? Ask this after a shot. The moderator does not count.
#[must_use]
pub fn enough_speakers(seats: &[Seat], user_takes_part: bool) -> bool {
    let active = seats.iter().filter(|seat| seat.in_the_game()).count();
    active >= 2 || (active == 1 && user_takes_part)
}
