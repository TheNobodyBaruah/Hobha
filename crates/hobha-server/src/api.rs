//! What each address does.

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::sse::{self, KeepAlive, Sse};
use axum::routing::{get, patch, post};
use axum::{Json, Router, middleware};
use futures::{Stream, StreamExt};
use hobha_context::system_prompt;
use hobha_domain::{
    AgentId, Progress, Seq, SessionId, SessionKind, SessionStatus, Setting, one_line,
};
use hobha_orchestrator::{checked, create};
use hobha_store::{NewAgent, NewSession, StoreError};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::guard::{self, Guard};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::saved::{
    add_agent, add_provider, change_agent, change_provider, delete_agent, delete_provider,
    list_agents, list_providers,
};
use crate::stream::follow;
use crate::wire::{
    AppChoices, NewSessionRequest, PickRequest, PromptPreview, SayRequest, SessionView, Update,
};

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
        .route("/api/agents", get(list_agents).post(add_agent))
        .route("/api/agents/{id}", patch(change_agent).delete(delete_agent))
        .route("/api/prompt-preview", post(preview))
        .route("/api/sessions", get(list_sessions).post(create_session))
        .route("/api/sessions/{id}", get(open_session))
        .route("/api/sessions/{id}/start", post(start))
        .route("/api/sessions/{id}/pause", post(pause))
        .route("/api/sessions/{id}/resume", post(resume))
        .route("/api/sessions/{id}/stop", post(stop))
        .route("/api/sessions/{id}/messages", post(say))
        .route("/api/sessions/{id}/floor", post(pick))
        .route("/api/sessions/{id}/settings", patch(change))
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
    }))
}

async fn save_choices(State(rooms): App, Body(choices): Body<AppChoices>) -> Done {
    let mut settings = rooms.store.app_settings().await?;
    let name = choices.user_name.as_deref().map(one_line);
    settings.user_name = name.filter(|name| !name.is_empty());
    settings.confirm_stop = choices.confirm_stop;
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
        prompt: system_prompt(&new, &new.settings, agent.id),
    });
    Ok(Json(previews.collect()))
}

#[derive(Deserialize)]
struct Which {
    state: SessionStatus,
}

/// Oldest first. Searching and listing everything come with the library (M2.5).
async fn list_sessions(
    State(rooms): App,
    query: Result<Query<Which>, QueryRejection>,
) -> Result<Json<Vec<SessionView>>, Problem> {
    let Ok(Query(Which { state })) = query else {
        return Err(Problem::invalid());
    };
    let mut views = Vec::new();
    for id in rooms.store.with_status(&[state]).await? {
        views.push(view(&rooms, id).await?);
    }
    Ok(Json(views))
}

async fn open_session(State(rooms): App, Id(id): Id) -> Result<Json<SessionView>, Problem> {
    Ok(Json(view(&rooms, id).await?))
}

async fn view(rooms: &Rooms, id: SessionId) -> Result<SessionView, Problem> {
    let setup = rooms.store.setup(id).await?;
    let events = rooms.store.events(id).await?;
    let replayed = Progress::replay(setup.settings.clone(), &events);
    let (session, progress) = replayed.map_err(StoreError::Refused)?;
    let now = rooms.clock().now();
    Ok(SessionView::new(setup, &session, progress, now))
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

/// Pressing Stop twice is not an error.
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
struct Id(SessionId);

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
