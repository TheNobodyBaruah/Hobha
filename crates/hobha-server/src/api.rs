//! What each address does.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router, middleware};
use futures::{Stream, StreamExt};
use hobha_context::system_prompt;
use hobha_domain::{
    AgentId, AgentState, Event, EventPayload, Progress, Seq, SessionId, SessionKind, SessionStatus,
    Setting, grants_after, model_name, one_line, was_told_the_rest,
};
use hobha_media::Loudness;
use hobha_orchestrator::{checked, create};
use hobha_store::{Found, ModelChoice, NewAgent, NewSession, Parent, Search, StoreError};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::commands::{get_image, read_sandbox};
use crate::documents::{add_document, drop_document, get_model, read_document, read_model, search};
use crate::guard::{self, Guard};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::saved::{
    add_agent, add_provider, change_agent, change_provider, delete_agent, delete_provider,
    list_agents, list_providers, thinking,
};
use crate::stream::follow;
use crate::tools::{approve, grant, list_tools};
use crate::voices::{get_voices, read_voices, try_voice};
use crate::web::{add_link, read_web_search, save_web_search};
use crate::wire::{
    AftertalkRequest, AftertalkView, AppChoices, FoundMessage, Knows, LibraryEntry, LibraryPage,
    NewSessionRequest, PickRequest, PrivateTalkView, PromptPreview, SayRequest, SessionView,
    ShotRequest, SkipRequest, Update,
};
use crate::{http_tools, mcp, studio, youtube};

pub type App = State<Arc<Rooms>>;
pub type Done = Result<StatusCode, Problem>;

pub fn router(rooms: Arc<Rooms>, guard: Arc<Guard>) -> Router {
    Router::new()
        .route("/api/settings", get(read_choices).put(save_choices))
        .route("/api/providers", get(list_providers).post(add_provider))
        .route(
            "/api/providers/{id}",
            patch(change_provider).delete(delete_provider),
        )
        .route("/api/providers/{id}/thinking", get(thinking))
        .route("/api/agents", get(list_agents).post(add_agent))
        .route("/api/agents/{id}", patch(change_agent).delete(delete_agent))
        .route("/api/documents", post(add_document))
        .route("/api/documents/link", post(add_link))
        .route("/api/documents/search", post(search))
        .route(
            "/api/documents/{id}",
            get(read_document).delete(drop_document),
        )
        .route("/api/search-model", get(read_model).post(get_model))
        .route("/api/voices", get(read_voices).post(get_voices))
        .route("/api/voices/sample", post(try_voice))
        .route("/api/recordings", get(studio::read))
        .route("/api/recordings/start", post(studio::start))
        .route("/api/recordings/stop", post(studio::stop))
        .route("/api/recordings/discard", post(studio::discard))
        .route("/api/recordings/cover", post(studio::cover))
        .route("/api/recordings/uncover", post(studio::uncover))
        .route("/api/recordings/holding-screen", post(studio::hold))
        .route("/api/recordings/come-back", post(studio::come_back))
        .route("/api/stream", get(youtube::read).put(youtube::save))
        .route("/api/stream/key", delete(youtube::delete_key))
        .route("/api/stream/start", post(studio::go_live))
        .route("/api/stream/try-again", post(studio::try_again))
        .route("/api/stream/end", post(studio::end_stream))
        .route("/api/tools", get(list_tools))
        .route("/api/sandbox", get(read_sandbox))
        .route("/api/sandbox/image", post(get_image))
        .route("/api/mcp-servers", get(mcp::list).post(mcp::add))
        .route(
            "/api/mcp-servers/{id}",
            patch(mcp::change).delete(mcp::delete),
        )
        .route("/api/mcp-servers/{id}/confirm", post(mcp::confirm))
        .route("/api/mcp-servers/{id}/look", post(mcp::look))
        .route("/api/mcp-servers/{id}/tools", put(mcp::choose))
        .route(
            "/api/http-tools",
            get(http_tools::list).post(http_tools::add),
        )
        .route(
            "/api/http-tools/{name}",
            patch(http_tools::change).delete(http_tools::delete),
        )
        .route("/api/web-search", get(read_web_search).put(save_web_search))
        .route("/api/prompt-preview", post(preview))
        .route("/api/sessions", get(list_sessions).post(create_session))
        .route(
            "/api/sessions/{id}",
            get(open_session).delete(delete_session),
        )
        .route("/api/sessions/{id}/aftertalks", post(open_aftertalk))
        .route("/api/sessions/{id}/read-on", post(read_on))
        .route("/api/sessions/{id}/model", put(change_model))
        .route("/api/sessions/{id}/start", post(start))
        .route("/api/sessions/{id}/pause", post(pause))
        .route("/api/sessions/{id}/resume", post(resume))
        .route("/api/sessions/{id}/stop", post(stop))
        .route("/api/sessions/{id}/messages", post(say))
        .route("/api/sessions/{id}/floor", post(pick))
        .route("/api/sessions/{id}/shot", post(fire).delete(take_back_shot))
        .route("/api/sessions/{id}/skip", post(skip))
        .route("/api/sessions/{id}/settings", patch(change))
        .route("/api/sessions/{id}/grants", put(grant))
        .route("/api/sessions/{id}/approvals/{call}", post(approve))
        .route("/api/sessions/{id}/events", get(events))
        .fallback(unknown)
        .method_not_allowed_fallback(unknown)
        .with_state(rooms)
        // Last, so that it also stands before the two fallbacks.
        .layer(middleware::from_fn_with_state(guard, guard::check))
}

async fn unknown() -> Problem {
    Problem::new(Reason::NotFound, "There is nothing at this address.")
}

async fn read_choices(State(rooms): App) -> Result<Json<AppChoices>, Problem> {
    let settings = rooms.store.app_settings().await?;
    Ok(Json(AppChoices {
        user_name: settings.user_name,
        confirm_stop: settings.confirm_stop,
        look: settings.look,
        realistic: settings.realistic,
        quality: settings.quality,
        movement: settings.movement,
        room: settings.room,
        automatic_camera: settings.automatic_camera,
        menu_open: settings.menu_open,
        summary_model: settings.summary_model,
        volume: settings.volume,
        muted: settings.muted,
        sound_effects: settings.sound_effects,
        voice_speed: settings.voice_speed,
    }))
}

async fn save_choices(State(rooms): App, Body(choices): Body<AppChoices>) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let loudness = Loudness {
        volume: choices.volume.min(100),
        muted: choices.muted,
        effects: choices.sound_effects,
    };
    // Before anything that can fail: whoever presses "Mute" must not hear anything more.
    rooms.speakers.set(loudness);
    rooms.voices.set(choices.voice_speed);
    let mut settings = rooms.store.app_settings().await?;
    settings.volume = loudness.volume;
    settings.muted = loudness.muted;
    settings.sound_effects = loudness.effects;
    settings.voice_speed = choices.voice_speed;
    let name = choices.user_name.as_deref().map(one_line);
    settings.user_name = name.filter(|name| !name.is_empty());
    settings.confirm_stop = choices.confirm_stop;
    settings.look = choices.look;
    settings.realistic = choices.realistic;
    settings.quality = choices.quality;
    settings.movement = choices.movement;
    settings.room = choices.room;
    settings.automatic_camera = choices.automatic_camera;
    settings.menu_open = choices.menu_open;
    settings.summary_model = choices.summary_model.and_then(|choice| {
        let model = model_name(&choice.model);
        (!model.is_empty()).then_some(ModelChoice { model, ..choice })
    });
    rooms.store.save_app_settings(&settings).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_session(
    State(rooms): App,
    Body(request): Body<NewSessionRequest>,
) -> Result<(StatusCode, Json<SessionView>), Problem> {
    let new = read_setup(&rooms, request).await?;
    create(&*rooms.store, &new).await?;
    Ok((StatusCode::CREATED, Json(view(&rooms, new.id).await?)))
}

async fn read_setup(rooms: &Rooms, request: NewSessionRequest) -> Result<NewSession, Problem> {
    let user_name = match request.user_name {
        Some(name) => Some(name),
        None => rooms.store.app_settings().await?.user_name,
    };
    let agents = request.agents.into_iter().map(|agent| NewAgent {
        id: AgentId(Uuid::new_v4()),
        role: agent.role,
        name: agent.name,
        avatar: agent.avatar,
        system_prompt: agent.system_prompt,
        provider: agent.provider,
        model: agent.model,
        thinking: agent.thinking,
        reads_at_most: agent.reads_at_most,
        voice: agent.voice.unwrap_or_else(|| agent.avatar.usual_voice()),
        grants: agent.grants,
    });
    Ok(NewSession {
        id: SessionId(Uuid::new_v4()),
        kind: SessionKind::Conversation,
        parent: None,
        topic: request.topic,
        terms: request.terms,
        user_name,
        settings: request.settings,
        agents: agents.collect(),
        documents: request.documents,
        at: rooms.clock().now(),
    })
}

/// What each agent would be told, in the order they sit (AGT-05). Nothing is saved.
async fn preview(
    State(rooms): App,
    Body(request): Body<NewSessionRequest>,
) -> Result<Json<Vec<PromptPreview>>, Problem> {
    let new = checked(&read_setup(&rooms, request).await?)?;
    let previews = new.agents.iter().map(|agent| PromptPreview {
        agent: agent.name.clone(),
        prompt: system_prompt(&new, agent.id),
    });
    Ok(Json(previews.collect()))
}

#[derive(Deserialize)]
struct Which {
    #[serde(default)]
    query: String,
    state: Option<SessionStatus>,
    older_than: Option<Uuid>,
}

/// How many conversations one answer has.
const LIBRARY_PAGE: u32 = 50;
/// How many of them are read at the same moment.
const READ_TOGETHER: usize = 8;

async fn list_sessions(
    State(rooms): App,
    query: Result<Query<Which>, QueryRejection>,
) -> Result<Json<LibraryPage>, Problem> {
    let Ok(Query(which)) = query else {
        return Err(Problem::invalid());
    };
    let query = which.query.replace('\0', ""); // Postgres refuses this invisible character
    let search = Search {
        words: query.split_whitespace().map(str::to_owned).collect(),
        status: which.state,
        older_than: which.older_than.map(SessionId),
        most: LIBRARY_PAGE + 1, // the last one only tells that there are more
    };
    let mut found = rooms.store.find(&search).await?;
    let more = found.len() > LIBRARY_PAGE as usize;
    found.truncate(LIBRARY_PAGE as usize);
    let ids: Vec<SessionId> = found.iter().map(|found| found.id).collect();
    let mut talks: HashMap<SessionId, Vec<PrivateTalkView>> = HashMap::new();
    for talk in rooms.store.private_talks(&ids, &search.words).await? {
        let conversation = talks.entry(talk.parent.session).or_default();
        conversation.push(PrivateTalkView {
            id: talk.id,
            agent: talk.parent.agent,
            messages: talk.messages,
            last_at: talk.last_at,
            files_written: rooms.workspaces.count(talk.id).await,
            message: talk.found.and_then(as_message),
        });
    }
    let entries = found.into_iter().map(|found| library_entry(&rooms, found));
    let mut entries = futures::stream::iter(entries).buffered(READ_TOGETHER);
    let mut conversations = Vec::new();
    while let Some(entry) = entries.next().await {
        if let Some(mut entry) = entry? {
            entry.private_talks = talks.remove(&entry.session.id).unwrap_or_default();
            conversations.push(entry);
        }
    }
    Ok(Json(LibraryPage {
        conversations,
        more,
    }))
}

/// `None` if it was deleted since it was found.
async fn library_entry(rooms: &Rooms, found: Found) -> Result<Option<LibraryEntry>, Problem> {
    let (session, events) = match read(rooms, found.id).await {
        Err(problem) if problem.reason == Reason::NotFound => return Ok(None),
        read => read?,
    };
    let message = events
        .into_iter()
        .find(|event| Some(event.seq) == found.message);
    Ok(Some(LibraryEntry {
        session,
        message: message.and_then(as_message),
        private_talks: Vec::new(), // they are read for all conversations at once
    }))
}

fn as_message(event: Event) -> Option<FoundMessage> {
    match event.payload {
        EventPayload::MessageCommitted { author, text, .. } => Some(FoundMessage {
            seq: event.seq,
            author,
            text,
        }),
        _ => None,
    }
}

async fn open_session(State(rooms): App, Id(id): Id) -> Result<Json<SessionView>, Problem> {
    Ok(Json(view(&rooms, id).await?))
}

#[derive(Deserialize)]
struct WhatElse {
    /// The videos too (HIST-08).
    #[serde(default)]
    recordings: bool,
}

async fn delete_session(
    State(rooms): App,
    Id(id): Id,
    also: Result<Query<WhatElse>, QueryRejection>,
) -> Done {
    let Ok(Query(also)) = also else {
        return Err(Problem::invalid());
    };
    rooms.delete(id, also.recordings).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn view(rooms: &Rooms, id: SessionId) -> Result<SessionView, Problem> {
    Ok(read(rooms, id).await?.0)
}

pub async fn read(rooms: &Rooms, id: SessionId) -> Result<(SessionView, Vec<Event>), Problem> {
    let mut setup = rooms.store.setup(id).await?;
    let events = rooms.store.events(id).await?;
    for agent in &mut setup.agents {
        agent.grants = grants_after(std::mem::take(&mut agent.grants), agent.id, &events);
    }
    for event in &events {
        setup.take_in(&event.payload);
    }
    let replayed = Progress::replay(setup.settings.clone(), &events);
    let (session, progress) = replayed.map_err(StoreError::Refused)?;
    let aftertalk = match setup.parent {
        Some(parent) => Some(about_aftertalk(rooms, parent, &setup, &events).await?),
        None => None,
    };
    let files = rooms.workspaces.count(id).await;
    let recordings = rooms.studio.videos_of(id).await?;
    let now = rooms.clock().now();
    let view = SessionView::new(setup, &session, progress, aftertalk, files, recordings, now);
    Ok((view, events))
}

async fn about_aftertalk(
    rooms: &Rooms,
    parent: Parent,
    setup: &NewSession,
    events: &[Event],
) -> Result<AftertalkView, Problem> {
    let before = rooms.store.session(parent.session).await?;
    let was_shot = before
        .seat(parent.agent)
        .is_some_and(|seat| seat.state == AgentState::Eliminated);
    let knows = match (was_shot, was_told_the_rest(events)) {
        (false, _) => Knows::Everything,
        (true, false) => Knows::UntilRemoved,
        (true, true) => Knows::TheRestToo,
    };
    let model = |agent: &NewAgent| (agent.provider, agent.model.clone());
    let there = rooms.store.setup(parent.session).await?.agents;
    let then = there.iter().find(|agent| agent.id == parent.agent);
    Ok(AftertalkView {
        parent: parent.session,
        agent: parent.agent,
        knows,
        other_model: then.map(model) != setup.agents.first().map(model),
    })
}

/// Goes on with the after-talk that there is with this agent, or makes one (AFT-01, AFT-05).
async fn open_aftertalk(
    State(rooms): App,
    Id(id): Id,
    Body(asked): Body<AftertalkRequest>,
) -> Result<(StatusCode, Json<SessionView>), Problem> {
    let parent = Parent {
        session: id,
        agent: asked.agent,
    };
    let (id, is_new) = rooms.aftertalk(parent).await?;
    let status = if is_new {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(view(&rooms, id).await?)))
}

/// AFT-07.
async fn change_model(State(rooms): App, Id(id): Id, Body(chosen): Body<ModelChoice>) -> Done {
    let talk = rooms.talk(id).await?;
    talk.change_model(chosen.provider, &chosen.model).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// AFT-06.
async fn read_on(State(rooms): App, Id(id): Id) -> Done {
    rooms.talk(id).await?.tell_the_rest().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn start(State(rooms): App, Id(id): Id) -> Done {
    rooms.talk(id).await?.start().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn pause(State(rooms): App, Id(id): Id) -> Done {
    rooms.talk(id).await?.pause().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn resume(State(rooms): App, Id(id): Id) -> Done {
    rooms.talk(id).await?.resume().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pressing Stop twice is not an error. In an after-talk it only cuts off the answer (AFT-05).
async fn stop(State(rooms): App, Id(id): Id) -> Done {
    match rooms.talk(id).await {
        Ok(talk) => talk.stop().await?,
        Err(problem) if problem.reason == Reason::Over => {}
        Err(problem) => return Err(problem),
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn say(State(rooms): App, Id(id): Id, Body(said): Body<SayRequest>) -> Done {
    rooms.talk(id).await?.say(&said.text, said.to).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn pick(State(rooms): App, Id(id): Id, Body(picked): Body<PickRequest>) -> Done {
    rooms.talk(id).await?.pick(picked.agent).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The user fires (ELM-14).
async fn fire(State(rooms): App, Id(id): Id, Body(shot): Body<ShotRequest>) -> Done {
    let talk = rooms.talk(id).await?;
    talk.fire(shot.target, &shot.reason).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Without a shot that waits, this is not an error.
async fn take_back_shot(State(rooms): App, Id(id): Id) -> Done {
    rooms.talk(id).await?.take_back_shot().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// VOI-06. If that turn is over already, this is not an error.
async fn skip(State(rooms): App, Id(id): Id, Body(skipped): Body<SkipRequest>) -> Done {
    rooms.talk(id).await?.skip(skipped.turn).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn change(State(rooms): App, Id(id): Id, Body(setting): Body<Setting>) -> Done {
    rooms.talk(id).await?.change(setting).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct After {
    #[serde(default)]
    after: u64,
}

async fn events(
    State(rooms): App,
    Id(id): Id,
    query: Result<Query<After>, QueryRejection>,
) -> Result<Sse<impl Stream<Item = Result<sse::Event, Infallible>>>, Problem> {
    let Ok(Query(After { after })) = query else {
        return Err(Problem::invalid());
    };
    let updates = follow(&rooms, id, Seq(after)).await?;
    let lines = updates.map(|update| Ok(line(&update)));
    // Sends something now and then, so that a lost connection is noticed.
    Ok(Sse::new(lines).keep_alive(KeepAlive::default()))
}

fn line(update: &Update) -> sse::Event {
    let line = sse::Event::default();
    let line = match update {
        Update::Event { event } => line.id(event.seq.0.to_string()),
        _ => line,
    };
    let text = serde_json::to_string(update).expect("updates can always be written as JSON");
    line.data(text)
}

/// The conversation named in the address.
pub struct Id(pub SessionId);

impl<S: Send + Sync> FromRequestParts<S> for Id {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Id, Problem> {
        let ItemId(id) = ItemId::from_request_parts(parts, state).await?;
        Ok(Id(SessionId(id)))
    }
}

/// The saved provider or agent named in the address.
pub struct ItemId(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for ItemId {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<ItemId, Problem> {
        match Path::<Uuid>::from_request_parts(parts, state).await {
            Ok(Path(id)) => Ok(ItemId(id)),
            Err(_) => Err(Problem::invalid()),
        }
    }
}

/// JSON sent with a request. axum's own `Json` answers a mistake with plain text, and this one with a
/// `Problem`.
pub struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = Problem;

    async fn from_request(request: Request, state: &S) -> Result<Body<T>, Problem> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(content)) => Ok(Body(content)),
            Err(_) => Err(Problem::invalid()),
        }
    }
}
