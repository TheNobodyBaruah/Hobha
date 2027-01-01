//! Streaming to YouTube (LIV-01 to LIV-08): where the stream goes, and the key for it. The key goes into the keychain, and
//! never comes back out through here (SEC-01).

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_media::{BadAddress, StreamAddress, StreamKey, Target};
use hobha_store::{Secrets, StoreError, StreamSize};

use crate::api::{App, Body, Done};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::saved::{in_keychain, read_secret};
use crate::wire::{StreamRequest, StreamView};

/// Its name in the keychain. There is one.
const STREAM_KEY: &str = "youtube-stream-key";

async fn view(rooms: &Rooms) -> Result<StreamView, StoreError> {
    let chosen = rooms.store.app_settings().await?.stream;
    Ok(StreamView {
        has_key: chosen.has_key,
        address: chosen.address.unwrap_or_default(),
        size: chosen.size,
        delayed: chosen.delayed,
    })
}

pub async fn read(State(rooms): App) -> Result<Json<StreamView>, Problem> {
    Ok(Json(view(&rooms).await?))
}

/// Everything is checked before anything is saved.
pub async fn save(
    State(rooms): App,
    Body(asked): Body<StreamRequest>,
) -> Result<Json<StreamView>, Problem> {
    let _others_wait = rooms.changing.lock().await;
    let address = StreamAddress::new(&asked.address)?;
    let key = match asked.key.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(key) => Some(StreamKey::new(key).ok_or_else(|| {
            Problem::new(
                Reason::BadKey,
                "That is not a stream key. Copy it again from YouTube Studio, without spaces and without the address.",
            )
        })?),
    };
    let mut settings = rooms.store.app_settings().await?;
    let had_key = settings.stream.has_key;
    settings.stream.address = Some(address.to_string());
    settings.stream.size = asked.size;
    settings.stream.delayed = asked.delayed;
    // First, so that no key is ever in the keychain without anybody knowing of it.
    settings.stream.has_key = had_key || key.is_some();
    rooms.store.save_app_settings(&settings).await?;
    if let Some(key) = key {
        let work = move |secrets: &dyn Secrets| secrets.save(STREAM_KEY, key.expose());
        let saved = in_keychain(&rooms, work).await;
        if saved.is_err() && !had_key {
            settings.stream.has_key = false;
            rooms.store.save_app_settings(&settings).await?;
        }
        saved?;
    }
    Ok(Json(view(&rooms).await?))
}

/// The key goes first. If that fails, the settings still say that there is one.
pub async fn delete_key(State(rooms): App) -> Done {
    let _others_wait = rooms.changing.lock().await;
    in_keychain(&rooms, |secrets| secrets.delete(STREAM_KEY)).await?;
    let mut settings = rooms.store.app_settings().await?;
    settings.stream.has_key = false;
    rooms.store.save_app_settings(&settings).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Only for the moment in which a stream begins.
pub async fn target(rooms: &Rooms) -> Result<Target, Problem> {
    let chosen = rooms.store.app_settings().await?.stream;
    let address = chosen.address.as_deref().ok_or_else(|| {
        Problem::new(
            Reason::NoStreamKey,
            "Hobha does not know where to stream yet. Enter the address and your stream key in Settings, under Streaming.",
        )
    })?;
    Ok(Target {
        address: StreamAddress::new(address)?,
        key: read_key(&rooms.secrets).await?,
        small: chosen.size == StreamSize::P720,
        delayed: chosen.delayed,
    })
}

async fn read_key(secrets: &Arc<dyn Secrets>) -> Result<StreamKey, Problem> {
    let missing = || {
        Problem::new(
            Reason::NoStreamKey,
            "Your stream key is missing. Enter it in Settings, under Streaming.",
        )
    };
    let saved = read_secret(secrets, STREAM_KEY).await;
    let saved = saved.map_err(|why| Problem::new(Reason::Keychain, &why))?;
    StreamKey::new(&saved.ok_or_else(missing)?).ok_or_else(missing)
}

impl From<BadAddress> for Problem {
    fn from(why: BadAddress) -> Problem {
        let reason = match why {
            BadAddress::NotEncrypted => Reason::NotEncrypted,
            BadAddress::NotYouTube => Reason::BadAddress,
        };
        Problem::new(reason, &why.to_string())
    }
}
