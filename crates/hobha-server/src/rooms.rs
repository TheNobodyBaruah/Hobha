//! The conversations that are open, with at most one actor for each (D6).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hobha_domain::{EventPayload, SessionId, SessionStatus, TimeLimit};
use hobha_orchestrator::{Clock, Connect, Conversation, LIVE_UPDATES, Live, Refused, recover_one};
use hobha_store::{EventStore, SavedItems, Secrets};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
use tokio::time::sleep;

use crate::problem::{Problem, Reason};
use crate::{Options, closed};

/// How long to wait before trying again to save the pause of a conversation that halted.
const RECOVERY_WAIT: Duration = Duration::from_secs(5);

pub struct Rooms {
    pub store: Arc<dyn EventStore>,
    pub saved: Arc<dyn SavedItems>,
    pub secrets: Arc<dyn Secrets>,
    /// Held while a provider or its key changes, because that takes several steps.
    pub changing_providers: tokio::sync::Mutex<()>,
    clock: Arc<dyn Clock>,
    connect: Arc<dyn Connect>,
    rooms: Mutex<HashMap<SessionId, Arc<Room>>>,
    closing: watch::Receiver<bool>,
}

/// One conversation that somebody watches or controls.
struct Room {
    /// It outlives the actor, so watching goes on when the conversation is opened again.
    live: broadcast::Sender<Live>,
    /// Locked while opening. Two requests at the same moment would otherwise start two actors.
    talk: tokio::sync::Mutex<Option<Conversation>>,
}

impl Rooms {
    pub fn new(options: Options, closing: watch::Receiver<bool>) -> Rooms {
        Rooms {
            store: options.store,
            saved: options.saved,
            secrets: options.secrets,
            changing_providers: tokio::sync::Mutex::default(),
            clock: options.clock,
            connect: options.connect,
            rooms: Mutex::default(),
            closing,
        }
    }

    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// The conversation, opened if it is not open yet.
    pub async fn talk(self: &Arc<Self>, id: SessionId) -> Result<Conversation, Problem> {
        self.store.session(id).await?; // so that no room is made for an unknown one
        let room = self.room(id);
        let mut talk = room.talk.lock().await;
        if *self.closing.borrow() {
            return Err(Problem::new(Reason::Closing, "Hobha is closing."));
        }
        if let Some(open) = &*talk
            && open.is_open()
        {
            return Ok(open.clone());
        }
        // Does nothing unless it halted.
        self.recover(id, &room).await?;
        let news = room.live.subscribe();
        let opened = Conversation::open_on(
            room.live.clone(),
            self.store.clone(),
            self.clock.clone(),
            self.connect.clone(),
            id,
        );
        let opened = opened.await?;
        *talk = Some(opened.clone());
        tokio::spawn(self.clone().look_after(id, room.clone(), news));
        Ok(opened)
    }

    /// A clock time also ends a paused conversation (the owner's decision), and only an open one looks at
    /// the clock. So after a start, those with such a limit are opened.
    pub async fn open_timed(self: Arc<Self>) {
        let paused = self.store.with_status(&[SessionStatus::Paused]).await;
        for id in paused.unwrap_or_default() {
            if let Err(problem) = self.open_if_timed(id).await {
                eprintln!(
                    "A paused conversation could not be opened: {}",
                    problem.message
                );
            }
        }
    }

    async fn open_if_timed(self: &Arc<Self>, id: SessionId) -> Result<(), Problem> {
        let begun_with = self.store.setup(id).await?.settings;
        let settings = begun_with.after(&self.store.events(id).await?);
        if let Some(TimeLimit::Until(_)) = settings.time_limit {
            self.talk(id).await?;
        }
        Ok(())
    }

    pub fn watch(&self, id: SessionId) -> broadcast::Receiver<Live> {
        self.room(id).live.subscribe()
    }

    pub fn closing(&self) -> watch::Receiver<bool> {
        self.closing.clone()
    }

    /// Closes every conversation, and waits until each pause is saved.
    pub async fn close(&self) {
        let rooms: Vec<Arc<Room>> = self.rooms.lock().unwrap().values().cloned().collect();
        for room in rooms {
            if let Some(talk) = room.talk.lock().await.take() {
                talk.close().await;
            }
        }
    }

    fn room(&self, id: SessionId) -> Arc<Room> {
        let mut rooms = self.rooms.lock().unwrap();
        let room = rooms.entry(id).or_insert_with(|| {
            let (live, _) = broadcast::channel(LIVE_UPDATES);
            Arc::new(Room {
                live,
                talk: tokio::sync::Mutex::new(None),
            })
        });
        room.clone()
    }

    async fn recover(&self, id: SessionId, room: &Room) -> Result<(), Refused> {
        let (store, clock) = (self.store.clone(), self.clock.clone());
        Ok(recover_one(store, clock, room.live.clone(), id).await?)
    }

    /// If the conversation halts, saves its pause as soon as that works. Until then it counts as
    /// running, and no other can start.
    async fn look_after(
        self: Arc<Self>,
        id: SessionId,
        room: Arc<Room>,
        mut news: broadcast::Receiver<Live>,
    ) {
        loop {
            let news = tokio::select! {
                news = news.recv() => news,
                () = closed(self.closing()) => return,
            };
            match news {
                Ok(Live::Halted { .. }) => break,
                Ok(Live::Event(event)) if event.payload == (EventPayload::SessionEnded {}) => {
                    return;
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
        loop {
            {
                let talk = room.talk.lock().await;
                let open_again = talk.as_ref().is_some_and(Conversation::is_open);
                if open_again || self.recover(id, &room).await.is_ok() {
                    return;
                }
            }
            tokio::select! {
                () = sleep(RECOVERY_WAIT) => {}
                () = closed(self.closing()) => return,
            }
        }
    }
}
