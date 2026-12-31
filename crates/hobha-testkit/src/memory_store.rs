use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use async_trait::async_trait;
use hobha_domain::{
    AgentId, Event, EventPayload, Seq, Session, SessionId, SessionKind, SessionStatus, UNFINISHED,
};
use hobha_store::{
    AddedTool, AddedTools, AppSettings, Document, Documents, EventStore, Found, HeldBack,
    McpServer, Meaning, MessagePiece, NewDocument, NewSession, Outline, Piece, PrivateTalk,
    Recordings, SavedAgent, SavedItems, SavedProvider, SavedRecording, Search, SearchIn,
    StoreError, ToolFrom, ToolRow, Unread,
};
use uuid::Uuid;

/// Keeps conversations in memory, for tests that do not need a database.
#[derive(Debug, Default)]
pub struct MemoryStore {
    saved: Mutex<HashMap<SessionId, Saved>>,
    app_settings: Mutex<AppSettings>,
    providers: Mutex<Vec<SavedProvider>>,
    agents: Mutex<Vec<SavedAgent>>,
    /// Their names.
    tools: Mutex<HashSet<String>>,
    mcp_servers: Mutex<Vec<McpServer>>,
    /// Their names are in `tools` too.
    added_tools: Mutex<Vec<AddedTool>>,
    deleted_tools: Mutex<BTreeSet<String>>,
    /// Oldest first.
    documents: Mutex<Vec<SavedDocument>>,
    /// Pieces of messages. In `piece`, the title is empty.
    messages: Mutex<Vec<(SessionId, Seq, SavedPiece)>>,
    recordings: Mutex<Vec<SavedRecording>>,
    held_back: Mutex<HashMap<SessionId, Vec<HeldBack>>>,
}

#[derive(Debug)]
struct SavedDocument {
    text: String,
    title: String,
    sha256: String,
    id: Uuid,
    pieces: Vec<SavedPiece>,
}

#[derive(Debug)]
struct SavedPiece {
    piece: Piece,
    /// The model, and what it made of the piece.
    meaning: Option<(String, Vec<f32>)>,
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
            let tools = self.tools.lock().unwrap();
            if !agent.grants.keys().all(|tool| tools.contains(tool)) {
                return Err(StoreError::UnknownTool);
            }
        }
        let documents = self.documents.lock().unwrap();
        let is_here = |id| documents.iter().any(|document| document.id == id);
        if !new.documents.iter().copied().all(is_here) {
            return Err(StoreError::UnknownDocument);
        }
        let first = new.first_event();
        let events = vec![first.clone()];
        let session = Session::replay(&events).map_err(StoreError::Refused)?;
        let mut saved = self.saved.lock().unwrap();
        if let Some(parent) = new.parent {
            let before = saved.get(&parent.session).ok_or(StoreError::NotFound)?;
            let mut agents = before.setup.agents.iter();
            if !agents.any(|agent| agent.id == parent.agent) {
                return Err(StoreError::NotFound);
            }
        }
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

    async fn aftertalks(&self, of: SessionId) -> Result<Vec<(AgentId, SessionId)>, StoreError> {
        let saved = self.saved.lock().unwrap();
        let mut found: Vec<&NewSession> = saved.values().map(|saved| &saved.setup).collect();
        found.sort_by_key(|setup| (setup.at, setup.id.0));
        let aftertalks = found.into_iter().filter_map(|setup| {
            let parent = setup.parent.filter(|parent| parent.session == of)?;
            Some((parent.agent, setup.id))
        });
        Ok(aftertalks.collect())
    }

    async fn private_talks(
        &self,
        of: &[SessionId],
        words: &[String],
    ) -> Result<Vec<PrivateTalk>, StoreError> {
        let saved = self.saved.lock().unwrap();
        let talks = saved.values().filter_map(|saved| {
            let parent = saved
                .setup
                .parent
                .filter(|parent| of.contains(&parent.session))?;
            let is_message =
                |event: &&Event| matches!(event.payload, EventPayload::MessageCommitted { .. });
            let messages: Vec<&Event> = saved.events.iter().filter(is_message).collect();
            Some(PrivateTalk {
                id: saved.setup.id,
                parent,
                messages: u32::try_from(messages.len()).unwrap_or(u32::MAX),
                last_at: messages.iter().map(|event| event.at).max()?,
                found: first_with(saved, words).cloned(),
            })
        });
        let mut talks: Vec<PrivateTalk> = talks.collect();
        talks.sort_by_key(|talk| (Reverse(talk.last_at), talk.id.0));
        Ok(talks)
    }

    async fn find(&self, search: &Search) -> Result<Vec<Found>, StoreError> {
        let words = &search.words;
        let message = |saved: &Saved| first_with(saved, words).map(|event| event.seq);
        let place = |saved: &Saved| (saved.setup.at, saved.setup.id.0);

        let saved = self.saved.lock().unwrap();
        let older_than = match search.older_than {
            Some(id) => match saved.get(&id) {
                Some(last) => Some(place(last)),
                None => return Ok(Vec::new()),
            },
            None => None,
        };
        let mut found: Vec<&Saved> = saved
            .values()
            .filter(|saved| saved.setup.kind == SessionKind::Conversation)
            .filter(|saved| older_than.is_none_or(|last| place(saved) < last))
            .filter(|saved| {
                search
                    .status
                    .is_none_or(|status| saved.session.status == status)
            })
            .filter(|one| {
                let is_its = |talk: &&Saved| {
                    let parent = talk.setup.parent;
                    parent.is_some_and(|parent| parent.session == one.setup.id)
                };
                has_all(&one.setup.topic, words)
                    || message(one).is_some()
                    || saved
                        .values()
                        .filter(is_its)
                        .any(|talk| message(talk).is_some())
            })
            .collect();
        found.sort_by_key(|saved| Reverse(place(saved)));
        let found = found.into_iter().take(search.most as usize);
        Ok(found
            .map(|saved| Found {
                id: saved.setup.id,
                message: message(saved),
            })
            .collect())
    }

    async fn delete(&self, id: SessionId) -> Result<(), StoreError> {
        let mut documents = self.documents.lock().unwrap();
        let mut saved = self.saved.lock().unwrap();
        let found = saved.get(&id).ok_or(StoreError::NotFound)?;
        if UNFINISHED.contains(&found.session.status) {
            return Err(StoreError::StillRunning);
        }
        let goes = |setup: &NewSession| {
            setup.id == id || setup.parent.is_some_and(|parent| parent.session == id)
        };
        let gone = saved.extract_if(|_, other| goes(&other.setup));
        let gone: Vec<NewSession> = gone.map(|(_, gone)| gone.setup).collect();
        for recording in &mut *self.recordings.lock().unwrap() {
            if gone.iter().any(|gone| recording.session == Some(gone.id)) {
                recording.session = None; // the video stays
            }
        }
        let mut held_back = self.held_back.lock().unwrap();
        held_back.retain(|id, _| !gone.iter().any(|gone| gone.id == *id));
        let used: Vec<Uuid> = gone.into_iter().flat_map(|gone| gone.documents).collect();
        documents.retain(|document| !used.contains(&document.id) || is_used(&saved, document.id));
        Ok(())
    }

    async fn save_tools(&self, tools: &[ToolRow]) -> Result<(), StoreError> {
        let names = tools.iter().map(|tool| tool.name.clone());
        self.tools.lock().unwrap().extend(names);
        Ok(())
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

#[async_trait]
impl AddedTools for MemoryStore {
    async fn mcp_servers(&self) -> Result<Vec<McpServer>, StoreError> {
        Ok(self.mcp_servers.lock().unwrap().clone())
    }

    async fn add_mcp_server(&self, server: &McpServer) -> Result<(), StoreError> {
        self.mcp_servers.lock().unwrap().push(server.clone());
        Ok(())
    }

    async fn change_mcp_server(&self, server: &McpServer) -> Result<(), StoreError> {
        let mut servers = self.mcp_servers.lock().unwrap();
        let old = servers.iter_mut().find(|old| old.id == server.id);
        *old.ok_or(StoreError::NotFound)? = server.clone();
        Ok(())
    }

    async fn delete_mcp_server(&self, id: Uuid) -> Result<(), StoreError> {
        let mut servers = self.mcp_servers.lock().unwrap();
        let place = servers.iter().position(|server| server.id == id);
        servers.remove(place.ok_or(StoreError::NotFound)?);
        let mut names = self.tools.lock().unwrap();
        self.added_tools.lock().unwrap().retain(|tool| {
            let goes = matches!(&tool.from, ToolFrom::Mcp { server, .. } if *server == id);
            if goes {
                names.remove(&tool.name);
                self.deleted_tools.lock().unwrap().insert(tool.name.clone());
            }
            !goes
        });
        Ok(())
    }

    async fn added_tools(&self) -> Result<Vec<AddedTool>, StoreError> {
        Ok(self.added_tools.lock().unwrap().clone())
    }

    async fn deleted_tools(&self) -> Result<Vec<String>, StoreError> {
        Ok(self.deleted_tools.lock().unwrap().iter().cloned().collect())
    }

    async fn add_tool(&self, tool: &AddedTool) -> Result<(), StoreError> {
        let deleted = self.deleted_tools().await?;
        if deleted
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&tool.name))
        {
            return Err(StoreError::NameTaken);
        }
        if let ToolFrom::Mcp { server, .. } = &tool.from
            && !self
                .mcp_servers
                .lock()
                .unwrap()
                .iter()
                .any(|one| one.id == *server)
        {
            return Err(StoreError::NotFound);
        }
        if !self.tools.lock().unwrap().insert(tool.name.clone()) {
            return Err(StoreError::NameTaken);
        }
        self.added_tools.lock().unwrap().push(tool.clone());
        Ok(())
    }

    async fn change_tool(&self, tool: &AddedTool) -> Result<(), StoreError> {
        let mut tools = self.added_tools.lock().unwrap();
        let old = tools.iter_mut().find(|old| old.name == tool.name);
        *old.ok_or(StoreError::NotFound)? = tool.clone();
        Ok(())
    }

    async fn delete_tool(&self, name: &str) -> Result<(), StoreError> {
        let mut tools = self.added_tools.lock().unwrap();
        let place = tools.iter().position(|tool| tool.name == name);
        tools.remove(place.ok_or(StoreError::NotFound)?);
        self.tools.lock().unwrap().remove(name);
        self.deleted_tools.lock().unwrap().insert(name.into());
        Ok(())
    }
}

#[async_trait]
impl Recordings for MemoryStore {
    async fn add_recording(&self, new: &SavedRecording) -> Result<(), StoreError> {
        let mut recordings = self.recordings.lock().unwrap();
        recordings.push(new.clone());
        recordings.sort_by_key(|one| (one.started_at, one.id));
        Ok(())
    }

    async fn recording(&self, id: Uuid) -> Result<SavedRecording, StoreError> {
        let recordings = self.recordings.lock().unwrap();
        let found = recordings.iter().find(|one| one.id == id);
        found.cloned().ok_or(StoreError::NotFound)
    }

    async fn recordings_of(&self, session: SessionId) -> Result<Vec<SavedRecording>, StoreError> {
        let recordings = self.recordings.lock().unwrap();
        let of = |one: &&SavedRecording| one.session == Some(session);
        Ok(recordings.iter().filter(of).cloned().collect())
    }

    async fn unfinished_recordings(&self) -> Result<Vec<SavedRecording>, StoreError> {
        let recordings = self.recordings.lock().unwrap();
        let unfinished = recordings.iter().filter(|one| one.is_unfinished());
        Ok(unfinished.cloned().collect())
    }

    async fn change_recording(&self, changed: &SavedRecording) -> Result<(), StoreError> {
        let mut recordings = self.recordings.lock().unwrap();
        let found = recordings.iter_mut().find(|one| one.id == changed.id);
        let found = found.ok_or(StoreError::NotFound)?;
        *found = SavedRecording {
            session: found.session,
            ..changed.clone()
        };
        Ok(())
    }

    async fn forget_recording(&self, id: Uuid) -> Result<(), StoreError> {
        let mut recordings = self.recordings.lock().unwrap();
        let place = recordings.iter().position(|one| one.id == id);
        recordings.remove(place.ok_or(StoreError::NotFound)?);
        Ok(())
    }

    async fn held_back(&self, session: SessionId) -> Result<Vec<HeldBack>, StoreError> {
        let held_back = self.held_back.lock().unwrap();
        Ok(held_back.get(&session).cloned().unwrap_or_default())
    }

    async fn hold_back(&self, session: SessionId, part: HeldBack) -> Result<(), StoreError> {
        let mut held_back = self.held_back.lock().unwrap();
        let parts = held_back.entry(session).or_default();
        parts.retain(|other| other.from != part.from);
        parts.push(part);
        parts.sort_by_key(|part| part.from);
        Ok(())
    }

    async fn end_held_back(&self) -> Result<(), StoreError> {
        let saved = self.saved.lock().unwrap();
        for (id, parts) in &mut *self.held_back.lock().unwrap() {
            let last = saved.get(id).map(|saved| saved.session.last_seq);
            for part in parts {
                part.to = part.to.or(last);
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Documents for MemoryStore {
    async fn add_document(&self, new: &NewDocument) -> Result<Uuid, StoreError> {
        let mut documents = self.documents.lock().unwrap();
        if let Some(there) = documents.iter().find(|there| there.sha256 == new.sha256) {
            return Ok(there.id);
        }
        let pieces = new.pieces.iter().map(|piece| SavedPiece {
            piece: Piece {
                id: Uuid::new_v4(),
                document: new.id,
                title: new.title.clone(),
                page: piece.page,
                text: piece.text.clone(),
            },
            meaning: None,
        });
        documents.push(SavedDocument {
            title: new.title.clone(),
            sha256: new.sha256.clone(),
            id: new.id,
            pieces: pieces.collect(),
            text: new.text.clone(),
        });
        Ok(new.id)
    }

    async fn document(&self, id: Uuid, model: &str) -> Result<Document, StoreError> {
        let documents = self.documents.lock().unwrap();
        let found = documents.iter().find(|document| document.id == id);
        let found = found.ok_or(StoreError::NotFound)?;
        let read = found.pieces.iter().filter(|piece| piece.is_read(model));
        Ok(Document {
            id,
            title: found.title.clone(),
            pieces: u32::try_from(found.pieces.len()).unwrap(),
            read: u32::try_from(read.count()).unwrap(),
        })
    }

    async fn drop_document(&self, id: Uuid) -> Result<(), StoreError> {
        let mut documents = self.documents.lock().unwrap();
        let saved = self.saved.lock().unwrap();
        documents.retain(|document| document.id != id || is_used(&saved, id));
        Ok(())
    }

    async fn drop_unused_documents(&self) -> Result<(), StoreError> {
        let mut documents = self.documents.lock().unwrap();
        let saved = self.saved.lock().unwrap();
        documents.retain(|document| is_used(&saved, document.id));
        Ok(())
    }

    async fn unread_pieces(&self, model: &str, most: u32) -> Result<Vec<Unread>, StoreError> {
        let take = |piece: &SavedPiece| {
            (!piece.is_read(model)).then(|| Unread {
                piece: piece.piece.id,
                text: piece.piece.text.clone(),
            })
        };
        let mut unread: Vec<Unread> = {
            let messages = self.messages.lock().unwrap();
            messages
                .iter()
                .filter_map(|(_, _, piece)| take(piece))
                .collect()
        };
        unread.extend(self.in_documents(None, take));
        Ok(unread.into_iter().take(most as usize).collect())
    }

    async fn save_meanings(&self, model: &str, read: &[Meaning]) -> Result<(), StoreError> {
        let mut documents = self.documents.lock().unwrap();
        let mut messages = self.messages.lock().unwrap();
        let pieces = documents
            .iter_mut()
            .flat_map(|document| &mut document.pieces);
        for piece in pieces.chain(messages.iter_mut().map(|(_, _, piece)| piece)) {
            if let Some(new) = read.iter().find(|new| new.piece == piece.piece.id) {
                piece.meaning = Some((model.to_owned(), new.numbers.clone()));
            }
        }
        Ok(())
    }

    async fn last_remembered(&self, session: SessionId) -> Result<Option<Seq>, StoreError> {
        let messages = self.messages.lock().unwrap();
        let own = messages.iter().filter(|(id, _, _)| *id == session);
        Ok(own.map(|(_, seq, _)| *seq).max())
    }

    async fn remember(
        &self,
        session: SessionId,
        messages: &[(Seq, Vec<String>)],
    ) -> Result<(), StoreError> {
        let mut saved = self.messages.lock().unwrap();
        for (seq, pieces) in messages {
            let pieces = pieces.iter().map(|text| SavedPiece {
                piece: Piece {
                    id: Uuid::new_v4(),
                    document: Uuid::nil(),
                    title: String::new(),
                    page: None,
                    text: text.clone(),
                },
                meaning: None,
            });
            saved.extend(pieces.map(|piece| (session, *seq, piece)));
        }
        Ok(())
    }

    async fn message_pieces(&self, ids: &[Uuid]) -> Result<Vec<MessagePiece>, StoreError> {
        let messages = self.messages.lock().unwrap();
        let wanted = |id: &Uuid| {
            let mut all = messages.iter();
            let (_, seq, piece) = all.find(|(_, _, piece)| piece.piece.id == *id)?;
            Some(MessagePiece {
                message: *seq,
                text: piece.piece.text.clone(),
            })
        };
        Ok(ids.iter().filter_map(wanted).collect())
    }

    /// Counts only how many of the words are in a piece, which is simpler than the real one.
    async fn find_by_words(
        &self,
        within: SearchIn<'_>,
        question: &str,
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError> {
        let words = |text: &str| -> HashSet<String> {
            let text = text.to_lowercase();
            let words = text.split(|letter: char| !letter.is_alphanumeric());
            words
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let asked = words(question);
        let found = self.within(within, |piece| {
            let shared = words(&piece.piece.text).intersection(&asked).count();
            (shared > 0).then_some((piece.piece.id, shared as f32))
        });
        Ok(best(found, most))
    }

    async fn find_by_meaning(
        &self,
        within: SearchIn<'_>,
        model: &str,
        question: &[f32],
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError> {
        let length = |numbers: &[f32]| numbers.iter().map(|n| n * n).sum::<f32>().sqrt();
        let found = self.within(within, |piece| {
            let (_, numbers) = piece.meaning.as_ref().filter(|(by, _)| by == model)?;
            let same: f32 = numbers.iter().zip(question).map(|(a, b)| a * b).sum();
            Some((piece.piece.id, same / (length(numbers) * length(question))))
        });
        Ok(best(found, most))
    }

    async fn outlines(&self, ids: &[Uuid]) -> Result<Vec<Outline>, StoreError> {
        let documents = self.documents.lock().unwrap();
        let outline = |id: &Uuid| {
            let found = documents.iter().find(|document| document.id == *id)?;
            Some(Outline {
                document: *id,
                title: found.title.clone(),
                last_page: found
                    .pieces
                    .iter()
                    .filter_map(|piece| piece.piece.page)
                    .max(),
                size: found.text.len() as u64,
            })
        };
        Ok(ids.iter().filter_map(outline).collect())
    }

    async fn whole_text(&self, id: Uuid) -> Result<String, StoreError> {
        let documents = self.documents.lock().unwrap();
        let found = documents.iter().find(|document| document.id == id);
        Ok(found.ok_or(StoreError::NotFound)?.text.clone())
    }

    async fn pieces(&self, ids: &[Uuid]) -> Result<Vec<Piece>, StoreError> {
        let all = self.in_documents(None, |piece| Some(piece.piece.clone()));
        let wanted = |id: &Uuid| all.iter().find(|piece| piece.id == *id).cloned();
        Ok(ids.iter().filter_map(wanted).collect())
    }
}

impl SavedPiece {
    fn is_read(&self, model: &str) -> bool {
        self.meaning.as_ref().is_some_and(|(by, _)| by == model)
    }
}

/// The ones with the most points first.
fn best(mut found: Vec<(Uuid, f32)>, most: u32) -> Vec<Uuid> {
    found.sort_by(|one, other| other.1.total_cmp(&one.1));
    found
        .into_iter()
        .take(most as usize)
        .map(|(id, _)| id)
        .collect()
}

fn is_used(saved: &HashMap<SessionId, Saved>, document: Uuid) -> bool {
    saved
        .values()
        .any(|saved| saved.setup.documents.contains(&document))
}

impl MemoryStore {
    /// What `take` makes of the pieces that may be searched.
    fn within<T>(&self, within: SearchIn<'_>, take: impl Fn(&SavedPiece) -> Option<T>) -> Vec<T> {
        match within {
            SearchIn::Documents(documents) => self.in_documents(Some(documents), take),
            SearchIn::Messages(session, seqs) => {
                let messages = self.messages.lock().unwrap();
                let these = messages
                    .iter()
                    .filter(|(id, seq, _)| *id == session && seqs.contains(seq));
                these.filter_map(|(_, _, piece)| take(piece)).collect()
            }
        }
    }

    /// What `take` makes of the pieces of these documents, or of all of them.
    fn in_documents<T>(
        &self,
        these: Option<&[Uuid]>,
        take: impl Fn(&SavedPiece) -> Option<T>,
    ) -> Vec<T> {
        let documents = self.documents.lock().unwrap();
        let wanted = documents
            .iter()
            .filter(|document| these.is_none_or(|these| these.contains(&document.id)));
        wanted
            .flat_map(|document| &document.pieces)
            .filter_map(take)
            .collect()
    }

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

/// Are all the words in this text, in capital or small letters?
fn has_all(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(&word.to_lowercase()))
}

/// The first message with all the words. Without words there is none.
fn first_with<'a>(saved: &'a Saved, words: &[String]) -> Option<&'a Event> {
    let mut events = saved.events.iter().filter(|_| !words.is_empty());
    events.find(|event| {
        matches!(&event.payload, EventPayload::MessageCommitted { text, .. } if has_all(text, words))
    })
}
