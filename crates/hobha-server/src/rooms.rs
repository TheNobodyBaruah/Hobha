//! The conversations that are open, with at most one actor for each (D6).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hobha_domain::{AgentId, SessionId, SessionKind, SessionStatus, TimeLimit, UNFINISHED};
use hobha_media::Speakers;
use hobha_orchestrator::{
    Clock, Connect, Conversation, LIVE_UPDATES, Live, Parts, Refused, Tools, create_aftertalk,
    recover_one,
};
use hobha_store::{EventStore, Parent, SavedItems, Secrets, StoreError};
use hobha_tools::GetPage;
use tokio::sync::{broadcast, watch};
use tokio::time::sleep;
use uuid::Uuid;

use crate::added::Added;
use crate::commands::Commands;
use crate::documents::Library;
use crate::problem::{Problem, Reason};
use crate::sound::Heard;
use crate::studio::Studio;
use crate::tools::BuiltIn;
use crate::voices::Voices;
use crate::workspaces::Workspaces;
use crate::{Options, closed};

/// How long to wait before trying again to save the pause of a conversation that halted.
const RECOVERY_WAIT: Duration = Duration::from_secs(5);

pub struct Rooms {
    pub store: Arc<dyn EventStore>,
    pub saved: Arc<dyn SavedItems>,
    pub secrets: Arc<dyn Secrets>,
    pub library: Arc<Library>,
    pub tools: Arc<dyn Tools>,
    pub added: Arc<Added>,
    pub commands: Arc<Commands>,
    pub workspaces: Workspaces,
    pub web: Arc<dyn GetPage>,
    pub speakers: Arc<dyn Speakers>,
    /// The same for all conversations, because only one of them speaks at a time.
    pub heard: Arc<Heard>,
    pub voices: Arc<Voices>,
    pub studio: Studio,
    /// Held while the settings, a provider or a key change, because that takes several steps.
    pub changing: tokio::sync::Mutex<()>,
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

impl Room {
    /// Is it open, or does somebody watch it? `look_after` holds the room of an open conversation.
    fn is_used(self: &Arc<Self>) -> bool {
        Arc::strong_count(self) > 1 || self.live.receiver_count() > 0
    }
}

impl Rooms {
    pub fn new(options: Options, closing: watch::Receiver<bool>) -> Rooms {
        let library = Library::new(options.documents, options.reader, options.model);
        let library = Arc::new(library);
        let workspaces = Workspaces::new(options.workspaces);
        let added = Added::new(options.added, options.secrets.clone(), options.web.clone());
        let added = Arc::new(added);
        let commands = Arc::new(Commands::new(options.sandbox));
        let voices = Voices::new(
            options.voices,
            options.cloud_voices,
            options.saved.clone(),
            options.secrets.clone(),
        );
        Rooms {
            store: options.store.clone(),
            saved: options.saved,
            secrets: options.secrets.clone(),
            tools: Arc::new(BuiltIn {
                store: options.store,
                library: library.clone(),
                workspaces: workspaces.clone(),
                web: options.web.clone(),
                secrets: options.secrets.clone(),
                added: added.clone(),
                commands: commands.clone(),
            }),
            added,
            commands,
            web: options.web,
            heard: Arc::new(Heard::new(options.speakers.clone())),
            speakers: options.speakers,
            voices: Arc::new(voices),
            studio: Studio::new(options.recorder, options.recordings, options.videos),
            library,
            workspaces,
            changing: tokio::sync::Mutex::default(),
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
        let opened = Conversation::open_on(
            room.live.clone(),
            Parts {
                store: self.store.clone(),
                clock: self.clock.clone(),
                connect: self.connect.clone(),
                files: self.library.clone(),
                tools: self.tools.clone(),
                sound: self.heard.clone(),
                voices: self.voices.clone(),
            },
            id,
        );
        let opened = opened.await?;
        *talk = Some(opened.clone());
        tokio::spawn(self.clone().look_after(id, room.clone(), opened.clone()));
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

    /// Closes every conversation, and waits until each pause is saved. So does a recording, at the same time.
    pub async fn close(&self) {
        tokio::join!(self.close_talks(), self.studio.close());
    }

    async fn close_talks(&self) {
        let rooms: Vec<Arc<Room>> = self.rooms.lock().unwrap().values().cloned().collect();
        for room in rooms {
            if let Some(talk) = room.talk.lock().await.take() {
                talk.close().await;
            }
        }
        // After the conversations, because their tools may still work.
        self.added.stop_all().await;
    }

    /// The after-talk with this agent, and whether it is a new one. There is one with each agent.
    pub async fn aftertalk(&self, parent: Parent) -> Result<(SessionId, bool), Problem> {
        self.store.session(parent.session).await?; // so that no room is made for an unknown one
        let room = self.room(parent.session);
        // While this is locked, the conversation cannot be deleted, and nobody else makes the same after-talk.
        let _others_wait = room.talk.lock().await;
        let there = self.store.aftertalks(parent.session).await?;
        if let Some((_, id)) = there.iter().find(|(agent, _)| *agent == parent.agent) {
            return Ok((*id, false));
        }
        let ids = (SessionId(Uuid::new_v4()), AgentId(Uuid::new_v4()));
        create_aftertalk(&*self.store, parent, ids, self.clock.now()).await?;
        Ok((ids.0, true))
    }

    /// Deletes a conversation that is not running, with its after-talks (HIST-08). Whoever watches one of them sees
    /// the end of the stream. Its videos stay on the disk, unless the user wants them gone too.
    pub async fn delete(&self, id: SessionId, with_videos: bool) -> Result<(), Problem> {
        let parent = self.store.setup(id).await?.parent; // so that no room is made for an unknown one
        // An after-talk must not be opened again while it is being deleted. A conversation is always locked before its
        // after-talks, so two requests can never wait for each other.
        let conversation = parent.map(|parent| self.room(parent.session));
        let _others_wait = match &conversation {
            Some(room) => Some(room.talk.lock().await),
            None => None,
        };
        let room = self.room(id);
        // While this is locked, nobody can open it, and no after-talk can be made.
        let mut talk = room.talk.lock().await;
        let session = self.store.session(id).await?;
        // An after-talk never ends. Even if it only waits for the user, it counts as running.
        if session.kind == SessionKind::Conversation && UNFINISHED.contains(&session.status) {
            return Err(StoreError::StillRunning.into());
        }
        self.studio.may_delete(id, with_videos).await?;
        let aftertalks = self.store.aftertalks(id).await?;
        let mut ids: Vec<SessionId> = aftertalks.into_iter().map(|(_, id)| id).collect();
        let rooms: Vec<Arc<Room>> = ids.iter().map(|id| self.room(*id)).collect();
        // Those that are open could write into what is being deleted.
        if let Some(open) = talk.take() {
            open.close().await;
        }
        let mut locked = Vec::new(); // until everything is gone
        for room in &rooms {
            let mut talk = room.talk.lock().await;
            if let Some(open) = talk.take() {
                open.close().await;
            }
            locked.push(talk);
        }
        ids.push(id);
        // If one of the folders cannot be taken away, all of them go back.
        let mut files = Vec::new();
        for id in &ids {
            files.push(self.workspaces.set_aside(*id).await?);
        }
        if with_videos {
            self.studio.delete_videos(id).await?;
        }
        self.store.delete(id).await?;
        for files in files {
            files.delete().await;
        }
        self.rooms.lock().unwrap().retain(|id, _| !ids.contains(id));
        Ok(())
    }

    /// Has the user fired in this conversation, and the shot still waits (ELM-14)? It never opens a conversation.
    pub async fn shot_waits(&self, id: SessionId) -> bool {
        let room = self.room(id);
        let talk = room.talk.lock().await;
        talk.as_ref().is_some_and(Conversation::shot_waits)
    }

    fn room(&self, id: SessionId) -> Arc<Room> {
        let mut rooms = self.rooms.lock().unwrap();
        // Somebody may look at hundreds of old conversations, and each room takes some memory.
        rooms.retain(|_, room| room.is_used());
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
    async fn look_after(self: Arc<Self>, id: SessionId, room: Arc<Room>, talk: Conversation) {
        tokio::select! {
            () = talk.closed() => {}
            () = closed(self.closing()) => return,
        }
        loop {
            {
                let talk = room.talk.lock().await;
                if talk.as_ref().is_some_and(Conversation::is_open) {
                    return; // somebody opened it again
                }
                // Does nothing if it has ended.
                match self.recover(id, &room).await {
                    Ok(()) | Err(Refused::Store(StoreError::NotFound)) => return,
                    Err(_) => {}
                }
            }
            tokio::select! {
                () = sleep(RECOVERY_WAIT) => {}
                () = closed(self.closing()) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hobha_domain::{Avatar, EndReason, Event, EventPayload, Role, Settings};
    use hobha_ingest::Reader;
    use hobha_orchestrator::{Providers, SystemClock};
    use hobha_store::{NewAgent, NewSession};
    use hobha_testkit::{
        MemoryStore, Notebook, PretendCloud, PretendModel, PretendRecorder, PretendVoices,
    };

    use super::*;

    struct Nobody;

    #[async_trait::async_trait]
    impl Connect for Nobody {
        async fn connect(&self, _: &NewSession) -> Providers {
            Providers::new()
        }

        async fn provider(&self, _: Uuid) -> Option<Arc<dyn hobha_llm::ChatProvider>> {
            None
        }
    }

    /// Reading many old conversations must not fill the memory (HIST-03).
    #[tokio::test]
    async fn hist_03_rooms_that_nobody_uses_go_away() {
        let store = Arc::new(MemoryStore::default());
        let mut ids = Vec::new();
        for n in 0..3 {
            let agent = |avatar| NewAgent {
                id: hobha_domain::AgentId(Uuid::new_v4()),
                role: Role::Speaker,
                name: format!("{avatar:?}"),
                avatar,
                system_prompt: String::new(),
                provider: None,
                model: "mock".into(),
                thinking: hobha_domain::Thinking::Usual,
                reads_at_most: None,
                voice: avatar.usual_voice(),
                grants: hobha_domain::Grants::new(),
            };
            let new = NewSession {
                id: SessionId(Uuid::new_v4()),
                kind: SessionKind::Conversation,
                parent: None,
                topic: format!("Topic {n}"),
                terms: String::new(),
                user_name: None,
                settings: Settings::default(),
                agents: Avatar::ALL[..2].iter().copied().map(agent).collect(),
                documents: Vec::new(),
                at: Utc::now(),
            };
            let first = store.create(&new).await.unwrap();
            ids.push(new.id);
            let reason = EndReason::UserStopped;
            let mut seq = first.seq;
            for payload in [
                EventPayload::SessionStarted {},
                EventPayload::SessionEnding { reason },
                EventPayload::SessionEnded {},
            ] {
                seq = seq.next();
                // The last one stays a draft.
                if n < 2 {
                    let event = Event {
                        seq,
                        payload,
                        ..first.clone()
                    };
                    store.append(&[event]).await.unwrap();
                }
            }
        }
        let (_closing, closing) = watch::channel(false);
        let options = Options {
            store,
            saved: Arc::new(MemoryStore::default()),
            added: Arc::new(MemoryStore::default()),
            secrets: Arc::new(Notebook::default()),
            clock: Arc::new(SystemClock),
            connect: Arc::new(Nobody),
            documents: Arc::new(MemoryStore::default()),
            reader: Arc::new(Reader::new("none".into())),
            model: Arc::new(PretendModel::default()),
            web: Arc::new(hobha_tools::Web::new().unwrap()),
            sandbox: Arc::new(hobha_sandbox::Container::with(&[])),
            voices: Arc::new(PretendVoices::default()),
            cloud_voices: Arc::new(PretendCloud::default()),
            speakers: Arc::new(hobha_media::Silent),
            recorder: Arc::new(PretendRecorder::default()),
            recordings: Arc::new(MemoryStore::default()),
            videos: "there-is-no-such-folder".into(),
            workspaces: "there-is-no-such-folder".into(),
            allowed_origins: Vec::new(),
        };
        let rooms = Arc::new(Rooms::new(options, closing));
        let open = |rooms: &Rooms| rooms.rooms.lock().unwrap().len();

        let first = rooms.watch(ids[0]);
        let second = rooms.watch(ids[1]);
        assert_eq!(open(&rooms), 2);
        drop(first);
        rooms
            .talk(ids[2])
            .await
            .map_err(|problem| problem.message)
            .unwrap();
        assert_eq!(open(&rooms), 2); // the first one is gone
        drop(second);
        drop(rooms.watch(ids[0]));
        // The draft is open, so it stays although nobody watches it.
        assert!(rooms.rooms.lock().unwrap().contains_key(&ids[2]));
        assert_eq!(open(&rooms), 2);
    }
}
