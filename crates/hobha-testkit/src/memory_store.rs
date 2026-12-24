use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use hobha_domain::{Event, Session, SessionId, SessionKind, SessionStatus};
use hobha_store::{EventStore, NewSession, StoreError};

/// Keeps conversations in memory, for tests that do not need a database.
#[derive(Debug, Default)]
pub struct MemoryStore {
    saved: Mutex<HashMap<SessionId, Saved>>,
}

#[derive(Debug)]
struct Saved {
    session: Session,
    events: Vec<Event>,
}

#[async_trait]
impl EventStore for MemoryStore {
    async fn create(&self, new: &NewSession) -> Result<Event, StoreError> {
        let first = new.first_event();
        let events = vec![first.clone()];
        let session = Session::replay(&events).map_err(StoreError::Refused)?;
        let mut saved = self.saved.lock().unwrap();
        if saved.contains_key(&new.id) {
            return Err(StoreError::AlreadyExists);
        }
        saved.insert(new.id, Saved { session, events });
        Ok(first)
    }

    async fn append(&self, event: &Event) -> Result<(), StoreError> {
        let mut saved = self.saved.lock().unwrap();
        let current = saved.get(&event.session).ok_or(StoreError::NotFound)?;
        let mut after = current.session.clone();
        after.apply(event).map_err(StoreError::Refused)?;

        let others = saved.values().filter(|other| other.session.id != after.id);
        if is_running(&after) && others.map(|other| &other.session).any(is_running) {
            return Err(StoreError::AnotherIsRunning);
        }
        let current = saved.get_mut(&event.session).ok_or(StoreError::NotFound)?;
        current.session = after;
        current.events.push(event.clone());
        Ok(())
    }

    async fn events(&self, id: SessionId) -> Result<Vec<Event>, StoreError> {
        let saved = self.saved.lock().unwrap();
        let found = saved.get(&id).ok_or(StoreError::NotFound)?;
        Ok(found.events.clone())
    }

    async fn session(&self, id: SessionId) -> Result<Session, StoreError> {
        let saved = self.saved.lock().unwrap();
        let found = saved.get(&id).ok_or(StoreError::NotFound)?;
        Ok(found.session.clone())
    }
}

/// HIST-05: one conversation at a time. After-talks do not count.
fn is_running(session: &Session) -> bool {
    session.kind == SessionKind::Conversation
        && matches!(
            session.status,
            SessionStatus::Running | SessionStatus::Ending
        )
}
