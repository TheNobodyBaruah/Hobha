//! Managing saved providers and agents (PRD section 10). Keys go into the keychain, and never come back
//! out through here (SEC-01).

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use hobha_context::reading_limit;
use hobha_domain::{Thinking, check_agent_name, model_name, one_line};
use hobha_llm::{Provider, ProviderError, Thinking as Choice, base_address};
use hobha_store::{SavedAgent, SavedProvider, Secrets, StoreError};
use serde::Deserialize;
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use uuid::Uuid;

use crate::api::{App, Body, Done, ItemId};
use crate::models::{address, check_address, service};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::tools::check_saved;
use crate::wire::{
    ProviderRequest, ProviderView, SavedAgentRequest, ThinkingSupport, ThinkingView,
};

type Created<T> = Result<(StatusCode, Json<T>), Problem>;

pub async fn list_providers(State(rooms): App) -> Result<Json<Vec<ProviderView>>, Problem> {
    let providers = rooms.saved.providers().await?;
    Ok(Json(providers.iter().map(view).collect()))
}

pub async fn add_provider(
    State(rooms): App,
    Body(request): Body<ProviderRequest>,
) -> Created<ProviderView> {
    let _others_wait = rooms.changing.lock().await;
    let _no_voice_reads_a_key = rooms.voices.forget_google().await;
    let (mut provider, key) = read(Uuid::new_v4(), request)?;
    check(&provider, key.is_some())?;
    rooms.saved.add_provider(&provider).await?;
    if let Some(key) = key {
        save_key(&rooms, &mut provider, key).await?;
    }
    Ok((StatusCode::CREATED, Json(view(&provider))))
}

pub async fn change_provider(
    State(rooms): App,
    ItemId(id): ItemId,
    Body(request): Body<ProviderRequest>,
) -> Result<Json<ProviderView>, Problem> {
    let _others_wait = rooms.changing.lock().await;
    let _no_voice_reads_a_key = rooms.voices.forget_google().await;
    let old = find(&rooms, id).await?;
    let (mut provider, key) = read(id, request)?;
    // A key belongs to one address. Sent to another, it would be in a stranger's hands.
    let same_address = address(&old) == address(&provider);
    if same_address {
        provider.key_name.clone_from(&old.key_name);
    }
    check(&provider, provider.key_name.is_some() || key.is_some())?;
    if !same_address {
        delete_key(&rooms, &old).await?;
    }
    rooms.saved.change_provider(&provider).await?;
    if let Some(key) = key {
        save_key(&rooms, &mut provider, key).await?;
    }
    Ok(Json(view(&provider)))
}

/// The key goes first. If that fails, the provider is still there and shows that something is left.
pub async fn delete_provider(State(rooms): App, ItemId(id): ItemId) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let _no_voice_reads_a_key = rooms.voices.forget_google().await;
    delete_key(&rooms, &find(&rooms, id).await?).await?;
    rooms.saved.delete_provider(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct WhichModel {
    model: String,
}

/// What a model can do about its thinking (THK-06). The key is neither read nor needed for this.
pub async fn thinking(
    State(rooms): App,
    ItemId(id): ItemId,
    query: Result<Query<WhichModel>, QueryRejection>,
) -> Result<Json<ThinkingView>, Problem> {
    let Ok(Query(WhichModel { model })) = query else {
        return Err(Problem::invalid());
    };
    let saved = find(&rooms, id).await?;
    let provider = Provider::new(service(saved.kind), address(&saved), None);
    let provider = provider.map_err(|_| Problem::invalid())?;
    let abilities = provider.abilities(&model_name(&model)).await;
    let choices = abilities.choices.into_iter().map(|choice| match choice {
        Choice::Usual => Thinking::Usual,
        Choice::Off => Thinking::Off,
        Choice::Low => Thinking::Low,
        Choice::Medium => Thinking::Medium,
        Choice::High => Thinking::High,
    });
    Ok(Json(ThinkingView {
        choices: choices.collect(),
        support: match abilities.support {
            hobha_llm::ThinkingSupport::CanTurnOff => ThinkingSupport::CanTurnOff,
            hobha_llm::ThinkingSupport::LowestIs(_) => ThinkingSupport::HasLowest,
            hobha_llm::ThinkingSupport::AlwaysOn => ThinkingSupport::AlwaysOn,
            hobha_llm::ThinkingSupport::NeverThinks => ThinkingSupport::NeverThinks,
            hobha_llm::ThinkingSupport::Unknown => ThinkingSupport::Unknown,
        },
    }))
}

pub async fn list_agents(State(rooms): App) -> Result<Json<Vec<SavedAgent>>, Problem> {
    Ok(Json(rooms.saved.agents().await?))
}

pub async fn add_agent(
    State(rooms): App,
    Body(request): Body<SavedAgentRequest>,
) -> Created<SavedAgent> {
    let agent = read_agent(&rooms, Uuid::new_v4(), request)?;
    rooms.saved.add_agent(&agent).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}

pub async fn change_agent(
    State(rooms): App,
    ItemId(id): ItemId,
    Body(request): Body<SavedAgentRequest>,
) -> Result<Json<SavedAgent>, Problem> {
    let agent = read_agent(&rooms, id, request)?;
    rooms.saved.change_agent(&agent).await?;
    Ok(Json(agent))
}

pub async fn delete_agent(State(rooms): App, ItemId(id): ItemId) -> Done {
    rooms.saved.delete_agent(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn read_agent(rooms: &Rooms, id: Uuid, request: SavedAgentRequest) -> Result<SavedAgent, Problem> {
    check_saved(&request.grants, &rooms.tools.known())?;
    let name = one_line(&request.name);
    check_agent_name(&name).map_err(Problem::from)?;
    Ok(SavedAgent {
        id,
        name,
        avatar: request.avatar,
        system_prompt: request.system_prompt.replace('\0', ""),
        provider: request.provider,
        model: model_name(&request.model),
        thinking: request.thinking,
        reads_at_most: request.reads_at_most.map(reading_limit),
        voice: request.voice,
        grants: request.grants,
    })
}

/// The provider without its key, and the key by itself.
fn read(id: Uuid, request: ProviderRequest) -> Result<(SavedProvider, Option<String>), Problem> {
    let label = one_line(&request.label);
    if label.is_empty() {
        return Err(Problem::new(Reason::NoLabel, "Give this provider a name."));
    }
    let key = tidy_key(request.key)?;
    let provider = SavedProvider {
        id,
        kind: request.kind,
        label,
        // Only an address that Hobha does not know itself is saved.
        address: service(request.kind).address().is_none().then(|| {
            let address = one_line(&request.address.unwrap_or_default());
            base_address(&address).to_owned()
        }),
        key_name: None,
    };
    Ok((provider, key))
}

/// A key as it was copied, or nothing if the field was left empty.
pub fn tidy_key(key: Option<String>) -> Result<Option<String>, Problem> {
    let key = key.unwrap_or_default().trim().to_owned();
    if !key.chars().all(|letter| letter.is_ascii_graphic()) {
        return Err(Problem::new(
            Reason::BadKey,
            "That is not a complete key. Copy it again, without spaces or line breaks.",
        ));
    }
    Ok((!key.is_empty()).then_some(key))
}

fn check(provider: &SavedProvider, has_key: bool) -> Result<(), Problem> {
    check_address(provider, has_key).map_err(|error| match error {
        ProviderError::NotEncrypted => Problem::new(
            Reason::NotEncrypted,
            "This address is not encrypted, so others could read the key. Use one that begins with \
             https.",
        ),
        _ => Problem::new(
            Reason::BadAddress,
            "This address cannot be used. It should look like https://example.com/v1, without a \
             password or a question mark in it.",
        ),
    })
}

async fn find(rooms: &Rooms, id: Uuid) -> Result<SavedProvider, Problem> {
    let mut providers = rooms.saved.providers().await?.into_iter();
    let found = providers.find(|provider| provider.id == id);
    Ok(found.ok_or(StoreError::NotFound)?)
}

fn view(provider: &SavedProvider) -> ProviderView {
    ProviderView {
        id: provider.id,
        kind: provider.kind,
        label: provider.label.clone(),
        address: address(provider).to_owned(),
        has_key: provider.key_name.is_some(),
    }
}

/// The name of the entry is saved before the key, so that no key is ever in the keychain without
/// something that points to it.
async fn save_key(rooms: &Rooms, provider: &mut SavedProvider, key: String) -> Result<(), Problem> {
    let is_new = provider.key_name.is_none();
    let name = provider
        .key_name
        .get_or_insert_with(|| format!("provider-{}", Uuid::new_v4()))
        .clone();
    if is_new {
        rooms.saved.change_provider(provider).await?;
    }
    let saved = in_keychain(rooms, move |secrets| secrets.save(&name, &key)).await;
    if saved.is_err() && is_new {
        provider.key_name = None;
        rooms.saved.change_provider(provider).await?;
    }
    saved
}

async fn delete_key(rooms: &Rooms, provider: &SavedProvider) -> Result<(), Problem> {
    let Some(name) = provider.key_name.clone() else {
        return Ok(());
    };
    in_keychain(rooms, move |secrets| secrets.delete(&name)).await
}

/// How long an agent waits for the keychain, which may ask the user something.
const KEYCHAIN: Duration = Duration::from_secs(20);

/// For a tool that needs it now. `None` means that it is not there.
pub async fn read_secret(secrets: &Arc<dyn Secrets>, name: &str) -> Result<Option<String>, String> {
    let (secrets, name) = (secrets.clone(), name.to_owned());
    let reading = spawn_blocking(move || secrets.read(&name));
    match timeout(KEYCHAIN, reading).await {
        Ok(Ok(Ok(found))) => Ok(found),
        _ => Err("The keychain with the key did not open.".into()),
    }
}

/// Waits as long as the user needs to unlock the keychain.
pub async fn in_keychain(
    rooms: &Rooms,
    work: impl FnOnce(&dyn Secrets) -> Result<(), String> + Send + 'static,
) -> Result<(), Problem> {
    let secrets: Arc<dyn Secrets> = rooms.secrets.clone();
    let done = spawn_blocking(move || work(&*secrets)).await;
    let done = done.unwrap_or_else(|panic| Err(panic.to_string()));
    done.map_err(|why| {
        let message = format!("Hobha could not use this computer's keychain: {why}.");
        Problem::new(Reason::Keychain, &message)
    })
}
