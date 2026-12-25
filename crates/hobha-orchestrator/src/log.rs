use std::sync::Arc;

use chrono::{DateTime, SubsecRound, Utc};
use hobha_domain::{Event, EventPayload, Progress, Seq, Session, SessionId, Visibility};
use hobha_store::{EventStore, NewSession, StoreError};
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
}

impl Log {
    pub async fn read(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        live: broadcast::Sender<Live>,
        id: SessionId,
    ) -> Result<Log, StoreError> {
        let setup = store.setup(id).await?;
        let mut unread = store.events(id).await?.into_iter();
        let first: Vec<Event> = unread.by_ref().take(1).collect();
        let mut log = Log {
            session: Session::replay(&first).map_err(StoreError::Refused)?,
            progress: Progress::new(setup.settings.clone()),
            events: first,
            store,
            clock,
            live,
            setup,
        };
        for event in unread {
            log.take_in(event)?;
        }
        Ok(log)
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
        self.events.push(event);
        Ok(())
    }
}
