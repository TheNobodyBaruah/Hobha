//! A conversation's current state, worked out from its events alone (decision D5).

use serde::{Deserialize, Serialize};

use crate::{
    AgentId, AgentState, Author, Control, EndReason, Event, EventPayload, Outcome, Seat, Seq,
    SessionId, SessionKind, SessionStatus, control,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub kind: SessionKind,
    pub status: SessionStatus,
    pub end_reason: Option<EndReason>,
    pub seats: Vec<Seat>,
    pub last_seq: Seq,
}

/// The events do not describe a possible conversation. This means a bug or a damaged database, not
/// something the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    /// The first event must be `SessionCreated`, and only the first.
    CreatedMustComeFirst,
    OtherSession,
    OutOfOrder {
        expected: Seq,
        found: Seq,
    },
    ImpossibleChange {
        status: SessionStatus,
    },
    /// The agent is not in this conversation, or its state does not allow this.
    AgentCannotDoThis(AgentId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AftertalkRefused {
    ConversationNotOver,
    NotAConversation,
    UnknownAgent,
}

impl Session {
    /// Rebuilds the state from all of a conversation's events, oldest first.
    pub fn replay(events: &[Event]) -> Result<Session, ReplayError> {
        let [first, rest @ ..] = events else {
            return Err(ReplayError::CreatedMustComeFirst);
        };
        let EventPayload::SessionCreated { kind, participants } = &first.payload else {
            return Err(ReplayError::CreatedMustComeFirst);
        };
        if first.seq != Seq::FIRST {
            return Err(ReplayError::OutOfOrder {
                expected: Seq::FIRST,
                found: first.seq,
            });
        }
        let mut session = Session {
            id: first.session,
            kind: *kind,
            status: SessionStatus::Draft,
            end_reason: None,
            seats: participants
                .iter()
                .map(|p| Seat::new(p.id, p.role))
                .collect(),
            last_seq: first.seq,
        };
        for event in rest {
            session.apply(event)?;
        }
        Ok(session)
    }

    /// Takes in one event that has been saved. On an error nothing changes.
    ///
    /// It does not ask whether a shot was within the rules: that was decided when it was fired, and
    /// the settings may have changed since.
    pub fn apply(&mut self, event: &Event) -> Result<(), ReplayError> {
        if event.session != self.id {
            return Err(ReplayError::OtherSession);
        }
        let expected = self.last_seq.next();
        if event.seq != expected {
            return Err(ReplayError::OutOfOrder {
                expected,
                found: event.seq,
            });
        }
        // Ended is final. While it is ending, words that were cut off are still saved.
        if self.status == SessionStatus::Ended {
            return Err(self.impossible_change());
        }
        if let Some(agent) = event.payload.agent()
            && self.seat(agent).is_none()
        {
            return Err(ReplayError::AgentCannotDoThis(agent));
        }
        match &event.payload {
            EventPayload::SessionCreated { .. } => return Err(ReplayError::CreatedMustComeFirst),
            EventPayload::SessionStarted {} => {
                self.change_status(Control::Start, SessionStatus::Running)?;
            }
            EventPayload::SessionPaused { .. } => {
                self.change_status(Control::Pause, SessionStatus::Paused)?;
            }
            EventPayload::SessionResumed {} => {
                self.change_status(Control::Resume, SessionStatus::Running)?;
            }
            EventPayload::SessionEnding { reason } => {
                self.change_status(Control::End, SessionStatus::Ending)?;
                self.end_reason = Some(*reason);
            }
            EventPayload::SessionEnded {} => {
                if self.status != SessionStatus::Ending {
                    return Err(self.impossible_change());
                }
                self.status = SessionStatus::Ended;
            }
            EventPayload::TurnStarted { agent, .. } => {
                if self.status != SessionStatus::Running {
                    return Err(self.impossible_change());
                }
                if !self.seat(*agent).is_some_and(Seat::can_speak) {
                    return Err(ReplayError::AgentCannotDoThis(*agent));
                }
            }
            EventPayload::ShotFired {
                shooter, target, ..
            } => self.apply_shot(*shooter, *target, event.seq)?,
            EventPayload::ToldTheRest {} | EventPayload::ModelChanged { .. } => {
                if self.kind != SessionKind::Aftertalk {
                    return Err(self.impossible_change());
                }
            }

            // These are part of the record, but do not change the state.
            EventPayload::TurnCancelled { .. }
            | EventPayload::MessageCommitted { .. }
            | EventPayload::ThoughtRecorded { .. }
            | EventPayload::ToolCallRequested { .. }
            | EventPayload::ToolApprovalAsked { .. }
            | EventPayload::ToolApprovalDecided { .. }
            | EventPayload::ToolCallFinished { .. }
            | EventPayload::GrantChanged { .. }
            | EventPayload::ToolsLeftOut { .. }
            | EventPayload::SummaryCreated { .. }
            | EventPayload::MessagesLeftOut { .. }
            | EventPayload::UsageRecorded { .. }
            | EventPayload::TimeWarning { .. }
            | EventPayload::SpeakerPicked { .. }
            | EventPayload::SettingChanged(_) => {}
        }
        self.last_seq = event.seq;
        Ok(())
    }

    #[must_use]
    pub fn seat(&self, agent: AgentId) -> Option<&Seat> {
        self.seats.iter().find(|seat| seat.id == agent)
    }

    /// AFT-01: a private chat may be opened with any agent, whatever happened to it, once the
    /// conversation has ended.
    pub fn check_aftertalk(&self, agent: AgentId) -> Result<(), AftertalkRefused> {
        if self.kind != SessionKind::Conversation {
            return Err(AftertalkRefused::NotAConversation);
        }
        if self.status != SessionStatus::Ended {
            return Err(AftertalkRefused::ConversationNotOver);
        }
        match self.seat(agent) {
            Some(_) => Ok(()),
            None => Err(AftertalkRefused::UnknownAgent),
        }
    }

    fn change_status(&mut self, request: Control, to: SessionStatus) -> Result<(), ReplayError> {
        match control(self.kind, self.status, request) {
            Ok(Outcome::Change) => {
                self.status = to;
                Ok(())
            }
            Ok(Outcome::AlreadyThere) | Err(_) => Err(self.impossible_change()),
        }
    }

    fn impossible_change(&self) -> ReplayError {
        ReplayError::ImpossibleChange {
            status: self.status,
        }
    }

    /// ELM-04: both agents change together, or neither does. Both are checked before either changes. If the user fired,
    /// only the target changes (ELM-14).
    fn apply_shot(
        &mut self,
        shooter: Author,
        target: AgentId,
        seq: Seq,
    ) -> Result<(), ReplayError> {
        if self.status != SessionStatus::Running {
            return Err(self.impossible_change());
        }
        let shooter = match shooter {
            Author::User => None,
            Author::Agent(agent) => Some(agent),
        };
        for agent in shooter.into_iter().chain([target]) {
            if shooter == Some(target) || !self.seat(agent).is_some_and(Seat::in_the_game) {
                return Err(ReplayError::AgentCannotDoThis(agent));
            }
        }
        for seat in &mut self.seats {
            if Some(seat.id) == shooter {
                seat.state = AgentState::Silenced;
                seat.state_seq = Some(seq);
            } else if seat.id == target {
                seat.state = AgentState::Eliminated;
                seat.state_seq = Some(seq);
            }
        }
        Ok(())
    }
}
