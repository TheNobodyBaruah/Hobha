//! Helpers shared by the tests in this folder.
#![allow(dead_code)] // each test file uses only some of them

use std::env;

use chrono::{DateTime, Utc};
use hobha_domain::*;
use hobha_store::*;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use uuid::Uuid;

/// Runs a test in a new, empty database, and deletes the database afterwards even if it fails.
pub async fn with_database<F, T>(test: F)
where
    F: FnOnce(String) -> T,
    T: Future<Output = ()> + Send + 'static,
{
    let server = env::var("HOBHA_DATABASE_URL").expect("HOBHA_DATABASE_URL, see compose.yaml");
    let name = format!("hobha_test_{}", Uuid::new_v4().simple());
    let mut admin = PgConnection::connect(&server).await.unwrap();
    let create = format!("CREATE DATABASE {name}");
    admin.execute(AssertSqlSafe(create)).await.unwrap();

    let (before_name, _) = server.rsplit_once('/').unwrap();
    let result = tokio::spawn(test(format!("{before_name}/{name}"))).await;

    let drop = format!("DROP DATABASE {name} WITH (FORCE)");
    admin.execute(AssertSqlSafe(drop)).await.unwrap();
    if let Err(failure) = result {
        std::panic::resume_unwind(failure.into_panic());
    }
}

pub fn time(seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + seconds, 123_456_000).unwrap()
}

/// A draft between this many speakers, with new ids.
pub fn draft(speakers: usize) -> NewSession {
    let agents = (0..speakers).map(|n| NewAgent {
        id: AgentId(Uuid::new_v4()),
        role: Role::Speaker,
        name: format!("Agent {n}"),
        avatar_id: format!("avatar-{n}"),
        system_prompt: "You like tea.".into(),
        provider: None,
        model: "mock".into(),
    });
    NewSession {
        id: SessionId(Uuid::new_v4()),
        kind: SessionKind::Conversation,
        parent: None,
        topic: "Tea or coffee?".into(),
        terms: "Be kind.".into(),
        settings: Settings::default(),
        agents: agents.collect(),
        at: time(0),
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
    store.append(&event).await?;
    Ok(event)
}

pub fn message(author: Author, text: &str) -> EventPayload {
    EventPayload::MessageCommitted {
        author,
        text: text.into(),
        to: None,
        replying_to: None,
        cut_off: false,
    }
}
