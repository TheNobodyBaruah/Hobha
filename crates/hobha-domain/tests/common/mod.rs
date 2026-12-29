//! Helpers shared by the tests in this folder.
#![allow(dead_code)] // each test file uses only some of them

use chrono::DateTime;
use hobha_domain::*;
use uuid::Uuid;

pub const SESSION: SessionId = SessionId(Uuid::from_u128(1000));

pub fn agent(number: u128) -> AgentId {
    AgentId(Uuid::from_u128(number))
}

/// An event in the test conversation, one second after the one before.
pub fn event(seq: u64, payload: EventPayload) -> Event {
    Event {
        session: SESSION,
        seq: Seq(seq),
        at: DateTime::from_timestamp(1_800_000_000 + seq as i64, 0).unwrap(),
        payload,
    }
}

/// A conversation and every event that made it.
pub struct Log {
    pub session: Session,
    pub events: Vec<Event>,
}

impl Log {
    pub fn draft(kind: SessionKind, participants: Vec<Participant>) -> Log {
        let events = vec![event(
            1,
            EventPayload::SessionCreated { kind, participants },
        )];
        Log {
            session: Session::replay(&events).unwrap(),
            events,
        }
    }

    /// Agents 1 to `speakers`, already talking.
    pub fn running(speakers: u128) -> Log {
        let participants = (1..=speakers).map(|n| participant(n, Role::Speaker));
        let mut log = Log::draft(SessionKind::Conversation, participants.collect());
        log.add(EventPayload::SessionStarted {}).unwrap();
        log
    }

    /// The same, with agent 99 as the moderator.
    pub fn running_with_moderator(speakers: u128) -> Log {
        let participants = (1..=speakers)
            .map(|n| participant(n, Role::Speaker))
            .chain([participant(99, Role::Moderator)]);
        let mut log = Log::draft(SessionKind::Conversation, participants.collect());
        log.add(EventPayload::SessionStarted {}).unwrap();
        log
    }

    /// Adds the next event, if the conversation accepts it.
    pub fn add(&mut self, payload: EventPayload) -> Result<Event, ReplayError> {
        let next = event(self.session.last_seq.next().0, payload);
        self.session.apply(&next)?;
        self.events.push(next.clone());
        Ok(next)
    }

    pub fn shoot(&mut self, shooter: u128, target: u128) -> Event {
        self.add(shot(shooter, target)).unwrap()
    }

    pub fn state(&self, number: u128) -> AgentState {
        self.session.seat(agent(number)).unwrap().state
    }
}

pub fn participant(number: u128, role: Role) -> Participant {
    Participant {
        id: agent(number),
        role,
    }
}

pub fn shot(shooter: u128, target: u128) -> EventPayload {
    EventPayload::ShotFired {
        shooter: Author::Agent(agent(shooter)),
        target: agent(target),
        reason: "It keeps repeating itself.".into(),
    }
}

/// A shot of the user.
pub fn users_shot(target: u128) -> EventPayload {
    EventPayload::ShotFired {
        shooter: Author::User,
        target: agent(target),
        reason: "It keeps repeating itself.".into(),
    }
}

pub fn message(number: u128, text: &str) -> EventPayload {
    EventPayload::MessageCommitted {
        author: Author::Agent(agent(number)),
        text: text.into(),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    }
}
