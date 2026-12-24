//! The agents at the table and what each may do (PRD section 5.2).

use serde::{Deserialize, Serialize};

use crate::{AgentId, Event, Seq, Visibility};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Active,
    /// Fired a shot: listens to the end, but never speaks again.
    Silenced,
    /// Was shot: hears nothing after the shot.
    Eliminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

    /// May this agent read `event` as part of the thread? An eliminated agent reads up to and
    /// including the shot that hit it.
    #[must_use]
    pub fn may_read(&self, event: &Event) -> bool {
        let still_listening = match self.state {
            AgentState::Active | AgentState::Silenced => true,
            AgentState::Eliminated => self.state_seq.is_some_and(|shot| event.seq <= shot),
        };
        still_listening && event.payload.visibility() == Visibility::Public
    }
}

/// ELM-09: can the conversation go on? Ask this after a shot. The moderator does not count.
#[must_use]
pub fn enough_speakers(seats: &[Seat], user_takes_part: bool) -> bool {
    let active = seats.iter().filter(|seat| seat.in_the_game()).count();
    active >= 2 || (active == 1 && user_takes_part)
}
