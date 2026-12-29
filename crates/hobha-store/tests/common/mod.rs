//! Helpers shared by the tests in this folder.
#![allow(dead_code, unused_imports)] // each test file uses only some of them

use chrono::{DateTime, Utc};
use hobha_domain::*;
use hobha_store::*;
pub use hobha_testkit::with_database;
use uuid::Uuid;

pub fn time(seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + seconds, 123_456_000).unwrap()
}

/// A draft between this many speakers, with new ids.
pub fn draft(speakers: usize) -> NewSession {
    let agents = (0..speakers).map(|n| NewAgent {
        id: AgentId(Uuid::new_v4()),
        role: Role::Speaker,
        name: format!("Agent {n}"),
        avatar: Avatar::ALL[n],
        system_prompt: "You like tea.".into(),
        provider: None,
        model: "mock".into(),
        thinking: Thinking::Usual,
        reads_at_most: (n == 0).then_some(5_000),
        voice: Voice::LOCAL[n],
        grants: Grants::new(),
    });
    NewSession {
        id: SessionId(Uuid::new_v4()),
        kind: SessionKind::Conversation,
        parent: None,
        topic: "Tea or coffee?".into(),
        terms: "Be kind.".into(),
        user_name: None,
        settings: Settings::default(),
        agents: agents.collect(),
        documents: Vec::new(),
        at: time(0),
    }
}

/// An after-talk with this agent of a conversation.
pub fn aftertalk(parent: &NewSession, agent: usize) -> NewSession {
    NewSession {
        kind: SessionKind::Aftertalk,
        parent: Some(Parent {
            session: parent.id,
            agent: parent.agents[agent].id,
        }),
        ..draft(1)
    }
}

/// Saves the next event of a conversation.
pub async fn add(
    store: &dyn EventStore,
    id: SessionId,
    payload: EventPayload,
) -> Result<Event, StoreError> {
    let seq = store.session(id).await?.last_seq.next();
    let event = Event {
        session: id,
        seq,
        at: time(seq.0.cast_signed()),
        payload,
    };
    store.append(std::slice::from_ref(&event)).await?;
    Ok(event)
}

pub fn message(author: Author, text: &str) -> EventPayload {
    EventPayload::MessageCommitted {
        author,
        text: text.into(),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    }
}
