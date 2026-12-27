use std::sync::Arc;

use chrono::{DateTime, SubsecRound, Utc};
use hobha_domain::{
    AgentId, Event, EventPayload, GrantMode, Progress, Seq, Session, SessionId, Visibility,
};
use hobha_store::{AppSettings, EventStore, NewSession, StoreError};
use hobha_tools::{GrantPolicy, Mode};
use tokio::sync::broadcast;

use crate::{Clock, Live};

/// One conversation's events, and the state they add up to. `record` is the only way to change it,
/// so the state can never be ahead of what was saved.
pub struct Log {
    store: Arc<dyn EventStore>,
    clock: Arc<dyn Clock>,
    live: broadcast::Sender<Live>,
    pub setup: NewSession,
    pub events: Vec<Event>,
    pub session: Session,
    pub progress: Progress,
    /// Who may use which tool now.
    pub policy: GrantPolicy<AgentId>,
}

impl Log {
    pub async fn read(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        live: broadcast::Sender<Live>,
        id: SessionId,
    ) -> Result<Log, StoreError> {
        let setup = store.setup(id).await?;
        let events = store.events(id).await?;
        let replayed = Progress::replay(setup.settings.clone(), &events);
        let (session, progress) = replayed.map_err(StoreError::Refused)?;
        let mut policy = GrantPolicy::default();
        for agent in &setup.agents {
            for (tool, mode) in &agent.grants {
                policy.set(agent.id, tool, permission(*mode));
            }
        }
        for event in &events {
            take_in_grant(&mut policy, &event.payload);
        }
        Ok(Log {
            store,
            clock,
            live,
            setup,
            events,
            session,
            progress,
            policy,
        })
    }

    pub async fn app_settings(&self) -> Result<AppSettings, StoreError> {
        self.store.app_settings().await
    }

    /// Saves what happened, and only then changes the state and tells the screen.
    pub async fn record(&mut self, payload: EventPayload) -> Result<Seq, StoreError> {
        self.record_together(vec![payload]).await?;
        Ok(self.session.last_seq)
    }

    /// The same for several things that must not be saved without each other.
    pub async fn record_together(&mut self, payloads: Vec<EventPayload>) -> Result<(), StoreError> {
        let at = self.now();
        let mut seq = self.session.last_seq;
        let mut events = Vec::with_capacity(payloads.len());
        for payload in payloads {
            seq = seq.next();
            events.push(Event {
                session: self.session.id,
                seq,
                at,
                payload,
            });
        }
        self.store.append(&events).await?;
        for event in events {
            self.take_in(event.clone())?;
            if event.payload.visibility() != Visibility::Internal {
                self.send(Live::Event(event));
            }
        }
        Ok(())
    }

    /// Never earlier than the last event, even if the computer's clock was set back. Postgres keeps
    /// six digits after the second.
    pub fn now(&self) -> DateTime<Utc> {
        let now = self.clock.now().trunc_subsecs(6);
        self.events.last().map_or(now, |last| now.max(last.at))
    }

    pub fn send(&self, live: Live) {
        // It fails when nobody is watching, which is fine.
        let _ = self.live.send(live);
    }

    fn take_in(&mut self, event: Event) -> Result<(), StoreError> {
        self.session.apply(&event).map_err(StoreError::Refused)?;
        self.progress.apply(&self.session, &event);
        take_in_grant(&mut self.policy, &event.payload);
        self.events.push(event);
        Ok(())
    }
}

fn take_in_grant(policy: &mut GrantPolicy<AgentId>, payload: &EventPayload) {
    if let EventPayload::GrantChanged { agent, tool, mode } = payload {
        policy.set(*agent, tool, permission(*mode));
    }
}

/// `hobha-tools` does not know Hobha's own types, so that other projects can use it.
fn permission(mode: GrantMode) -> Mode {
    match mode {
        GrantMode::Allow => Mode::Allow,
        GrantMode::Ask => Mode::Ask,
        GrantMode::Deny => Mode::Deny,
    }
}
