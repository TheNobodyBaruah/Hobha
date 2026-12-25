use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use hobha_domain::{Event, Session, SessionId, SessionKind, SessionStatus, UNFINISHED};
use hobha_store::{
    AppSettings, EventStore, NewSession, SavedAgent, SavedItems, SavedProvider, StoreError,
};
use uuid::Uuid;

/// Keeps conversations in memory, for tests that do not need a database.
#[derive(Debug, Default)]
pub struct MemoryStore {
    saved: Mutex<HashMap<SessionId, Saved>>,
    app_settings: Mutex<AppSettings>,
    providers: Mutex<Vec<SavedProvider>>,
    agents: Mutex<Vec<SavedAgent>>,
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
        for agent in &new.agents {
            self.check_provider(agent.provider)?;
        }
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

    async fn append(&self, events: &[Event]) -> Result<(), StoreError> {
        let Some(id) = events.first().map(|event| event.session) else {
            return Ok(());
        };
        let mut saved = self.saved.lock().unwrap();
        let current = saved.get(&id).ok_or(StoreError::NotFound)?;
        let mut after = current.session.clone();
        for event in events {
            after.apply(event).map_err(StoreError::Refused)?;
        }

        let others = saved.values().filter(|other| other.session.id != after.id);
        if is_running(&after) && others.map(|other| &other.session).any(is_running) {
            return Err(StoreError::AnotherIsRunning);
        }
        let current = saved.get_mut(&id).ok_or(StoreError::NotFound)?;
        current.session = after;
        current.events.extend_from_slice(events);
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

    async fn with_status(&self, any_of: &[SessionStatus]) -> Result<Vec<SessionId>, StoreError> {
        let saved = self.saved.lock().unwrap();
        let mut found: Vec<&Saved> = saved
            .values()
            .filter(|saved| any_of.contains(&saved.session.status))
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

#[async_trait]
impl SavedItems for MemoryStore {
    async fn providers(&self) -> Result<Vec<SavedProvider>, StoreError> {
        Ok(self.providers.lock().unwrap().clone())
    }

    async fn add_provider(&self, provider: &SavedProvider) -> Result<(), StoreError> {
        self.providers.lock().unwrap().push(provider.clone());
        Ok(())
    }

    async fn change_provider(&self, provider: &SavedProvider) -> Result<(), StoreError> {
        let mut providers = self.providers.lock().unwrap();
        let old = providers.iter_mut().find(|old| old.id == provider.id);
        *old.ok_or(StoreError::NotFound)? = provider.clone();
        Ok(())
    }

    async fn delete_provider(&self, id: Uuid) -> Result<(), StoreError> {
        let mut providers = self.providers.lock().unwrap();
        let place = providers.iter().position(|provider| provider.id == id);
        providers.remove(place.ok_or(StoreError::NotFound)?);
        for agent in self.agents.lock().unwrap().iter_mut() {
            if agent.provider == Some(id) {
                agent.provider = None;
            }
        }
        for conversation in self.saved.lock().unwrap().values_mut() {
            for agent in &mut conversation.setup.agents {
                if agent.provider == Some(id) {
                    agent.provider = None;
                }
            }
        }
        Ok(())
    }

    async fn agents(&self) -> Result<Vec<SavedAgent>, StoreError> {
        let mut agents = self.agents.lock().unwrap().clone();
        agents.sort_by_key(|agent| (agent.name.to_lowercase(), agent.id));
        Ok(agents)
    }

    async fn add_agent(&self, agent: &SavedAgent) -> Result<(), StoreError> {
        self.check_provider(agent.provider)?;
        self.agents.lock().unwrap().push(agent.clone());
        Ok(())
    }

    async fn change_agent(&self, agent: &SavedAgent) -> Result<(), StoreError> {
        self.check_provider(agent.provider)?;
        let mut agents = self.agents.lock().unwrap();
        let old = agents.iter_mut().find(|old| old.id == agent.id);
        *old.ok_or(StoreError::NotFound)? = agent.clone();
        Ok(())
    }

    async fn delete_agent(&self, id: Uuid) -> Result<(), StoreError> {
        let mut agents = self.agents.lock().unwrap();
        let place = agents.iter().position(|agent| agent.id == id);
        agents.remove(place.ok_or(StoreError::NotFound)?);
        Ok(())
    }
}

impl MemoryStore {
    fn check_provider(&self, id: Option<Uuid>) -> Result<(), StoreError> {
        let providers = self.providers.lock().unwrap();
        match id {
            Some(id) if !providers.iter().any(|provider| provider.id == id) => {
                Err(StoreError::UnknownProvider)
            }
            _ => Ok(()),
        }
    }
}

/// HIST-05: one conversation at a time. After-talks do not count.
fn is_running(session: &Session) -> bool {
    session.kind == SessionKind::Conversation && UNFINISHED.contains(&session.status)
}
