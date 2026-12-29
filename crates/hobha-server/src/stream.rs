//! The event stream of one conversation: first what was saved, then what happens.

use std::collections::VecDeque;
use std::sync::Arc;

use futures::Stream;
use hobha_domain::{Author, Event, EventPayload, Seq, SessionId, Visibility};
use hobha_orchestrator::Live;
use hobha_store::{EventStore, StoreError};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};

use crate::closed;
use crate::rooms::Rooms;
use crate::wire::Update;

/// Follows one conversation for one viewer. Every event is sent exactly once and in order, however
/// slow the viewer is, because whatever was missed is read from the store again.
struct Follower {
    id: SessionId,
    store: Arc<dyn EventStore>,
    live: broadcast::Receiver<Live>,
    closing: watch::Receiver<bool>,
    /// The newest event the viewer has.
    last: Seq,
    open_turn: Option<Seq>,
    ended: bool,
    ready: VecDeque<Update>,
}

/// Everything after `after`. It ends when the conversation has ended or the app closes.
pub async fn follow(
    rooms: &Rooms,
    id: SessionId,
    after: Seq,
) -> Result<impl Stream<Item = Update> + Send + use<>, StoreError> {
    rooms.store.session(id).await?; // so that no room is made for an unknown one
    let mut follower = Follower {
        id,
        store: rooms.store.clone(),
        // Before the store is read. The other way round, whatever is saved in between would be lost.
        live: rooms.watch(id),
        closing: rooms.closing(),
        last: after,
        open_turn: None,
        ended: false,
        ready: VecDeque::new(),
    };
    follower.catch_up().await?;
    follower.mark_gap();
    Ok(futures::stream::unfold(follower, async |mut follower| {
        let update = follower.next().await?;
        Some((update, follower))
    }))
}

impl Follower {
    async fn next(&mut self) -> Option<Update> {
        loop {
            if let Some(update) = self.ready.pop_front() {
                return Some(update);
            }
            if self.ended {
                return None;
            }
            let news = tokio::select! {
                news = self.live.recv() => news,
                () = closed(self.closing.clone()) => return None,
            };
            match news {
                Ok(live) => self.hear(live).await.ok()?,
                Err(RecvError::Lagged(_)) => {
                    self.catch_up().await.ok()?;
                    self.mark_gap();
                }
                Err(RecvError::Closed) => return None,
            }
        }
    }

    async fn hear(&mut self, live: Live) -> Result<(), StoreError> {
        // Words can wait in line behind an event that was already read from the store. They then
        // belong to a turn that is over.
        let is_open = |turn| self.open_turn == Some(turn);
        match live {
            Live::Event(event) if event.seq <= self.last => {}
            Live::Event(event) if event.seq == self.last.next() => self.take(event),
            // Events that never leave the backend are not announced, so numbers can be missing.
            Live::Event(_) => self.catch_up().await?,
            Live::Text { agent, turn, text } if is_open(turn) => {
                self.ready.push_back(Update::Text { agent, turn, text });
            }
            Live::Sentence {
                agent,
                turn,
                text,
                loudness,
                unspoken,
            } if is_open(turn) => self.ready.push_back(Update::Sentence {
                agent,
                turn,
                text,
                loudness,
                unspoken,
            }),
            Live::VoiceFailed { agent, turn, why } if is_open(turn) => {
                self.ready
                    .push_back(Update::VoiceFailed { agent, turn, why });
            }
            Live::Thought { agent, turn, text } if is_open(turn) => {
                self.ready.push_back(Update::Thought { agent, turn, text });
            }
            Live::Retrying {
                agent,
                turn,
                seconds,
                rate_limit,
                why,
            } if is_open(turn) => self.ready.push_back(Update::Retrying {
                agent,
                turn,
                seconds,
                rate_limit,
                why,
            }),
            Live::Text { .. }
            | Live::Sentence { .. }
            | Live::VoiceFailed { .. }
            | Live::Thought { .. }
            | Live::Retrying { .. } => {}
            // It is repeated, so an old one can be left out.
            Live::WaitingForUser => {
                if self.live.is_empty() {
                    self.ready.push_back(Update::WaitingForUser);
                }
            }
            // Only while that goes on. An event that comes later says that it is over.
            Live::WritingSummary => {
                if self.live.is_empty() {
                    self.ready.push_back(Update::WritingSummary);
                }
            }
            Live::Halted { .. } => self.ready.push_back(Update::Halted), // the reason is technical
        }
        Ok(())
    }

    /// Reads from the store whatever the viewer does not have yet.
    async fn catch_up(&mut self) -> Result<(), StoreError> {
        let events = self.store.events(self.id).await?;
        if let Some(newest) = events.last() {
            self.last = self.last.min(newest.seq); // the viewer may have asked for too much
        }
        for event in events {
            self.take(event);
        }
        Ok(())
    }

    fn take(&mut self, event: Event) {
        match &event.payload {
            EventPayload::TurnStarted { .. } => self.open_turn = Some(event.seq),
            EventPayload::TurnCancelled { .. }
            | EventPayload::MessageCommitted {
                author: Author::Agent(_),
                ..
            } => self.open_turn = None,
            EventPayload::SessionEnded {} => self.ended = true,
            _ => {}
        }
        if event.seq > self.last {
            self.last = event.seq;
            if event.payload.visibility() != Visibility::Internal {
                self.ready.push_back(Update::Event { event });
            }
        }
    }

    fn mark_gap(&mut self) {
        if self.open_turn.is_some() {
            self.ready.push_back(Update::Gap);
        }
    }
}
