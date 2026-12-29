use std::ops::Deref;
use std::sync::Arc;

use chrono::{DateTime, SubsecRound, Utc};
use hobha_context::Before;
use hobha_domain::{Event, EventPayload, Progress, Seq, Session, SessionId, Visibility};
use hobha_store::{AppSettings, EventStore, Parent, StoreError};
use hobha_tools::GrantPolicy;
use tokio::sync::broadcast;

use crate::known::{Known, permission, take_in_grant};
use crate::{Clock, Live};

/// One conversation's events, and the state they add up to. `record` is the only way to change it,
/// so the state can never be ahead of what was saved.
pub struct Log {
    store: Arc<dyn EventStore>,
    clock: Arc<dyn Clock>,
    live: broadcast::Sender<Live>,
    known: Known,
}

/// So everything that is known can be read directly from the log, but only `record` can change it.
impl Deref for Log {
    type Target = Known;

    fn deref(&self) -> &Known {
        &self.known
    }
}

impl Log {
    pub async fn read(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        live: broadcast::Sender<Live>,
        id: SessionId,
    ) -> Result<Log, StoreError> {
        let mut setup = store.setup(id).await?;
        let events = store.events(id).await?;
        let replayed = Progress::replay(setup.settings.clone(), &events);
        let (session, progress) = replayed.map_err(StoreError::Refused)?;
        let before = match setup.parent {
            Some(parent) => Some(read_before(&*store, parent).await?),
            None => None,
        };
        let mut policy = GrantPolicy::default();
        for agent in &setup.agents {
            for (tool, mode) in &agent.grants {
                policy.set(agent.id, tool, permission(*mode));
            }
        }
        for event in &events {
            take_in_grant(&mut policy, &event.payload);
            setup.take_in(&event.payload);
        }
        Ok(Log {
            store,
            clock,
            live,
            known: Known {
                setup,
                before,
                events,
                session,
                progress,
                policy,
            },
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
            let taken = self.known.take_in(event.clone());
            taken.map_err(StoreError::Refused)?;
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
}

/// The conversation before an after-talk, as its agent has it.
pub async fn read_before(store: &dyn EventStore, parent: Parent) -> Result<Before, StoreError> {
    let events = store.events(parent.session).await?;
    Ok(Before {
        setup: store.setup(parent.session).await?,
        session: Session::replay(&events).map_err(StoreError::Refused)?,
        events,
        agent: parent.agent,
    })
}
