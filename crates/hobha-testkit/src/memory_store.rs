use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use hobha_domain::{Event, Session, SessionId, SessionKind, SessionStatus};
use hobha_store::{AppSettings, EventStore, NewSession, StoreError};

/// Keeps conversations in memory, for tests that do not need a database.
#[derive(Debug, Default)]
pub struct MemoryStore {
    saved: Mutex<HashMap<SessionId, Saved>>,
    app_settings: Mutex<AppSettings>,
}

#[derive(Debug)]
struct Saved {
    setup: NewSession,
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
        let setup = new.clone();
        saved.insert(
            new.id,
            Saved {
                setup,
                session,
                events,
            },
        );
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

    async fn setup(&self, id: SessionId) -> Result<NewSession, StoreError> {
        let saved = self.saved.lock().unwrap();
        let found = saved.get(&id).ok_or(StoreError::NotFound)?;
        Ok(found.setup.clone())
    }

    async fn unfinished(&self) -> Result<Vec<SessionId>, StoreError> {
        let saved = self.saved.lock().unwrap();
        let mut found: Vec<&Saved> = saved
            .values()
            .filter(|saved| is_unfinished(&saved.session))
            .collect();
        found.sort_by_key(|saved| (saved.setup.at, saved.setup.id.0));
        Ok(found.iter().map(|saved| saved.setup.id).collect())
    }

    async fn app_settings(&self) -> Result<AppSettings, StoreError> {
        Ok(self.app_settings.lock().unwrap().clone())
    }

    async fn save_app_settings(&self, settings: &AppSettings) -> Result<(), StoreError> {
        *self.app_settings.lock().unwrap() = settings.clone();
        Ok(())
    }
}

/// HIST-05: one conversation at a time. After-talks do not count.
fn is_running(session: &Session) -> bool {
    session.kind == SessionKind::Conversation && is_unfinished(session)
}

fn is_unfinished(session: &Session) -> bool {
    matches!(
        session.status,
        SessionStatus::Running | SessionStatus::Ending
    )
}
