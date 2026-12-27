//! The open internet: pages for agents, links as documents, and the search service that the user chose
//! (CONV-03, TOOL-10, SEC-04).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_domain::one_line;
use hobha_store::{EventStore, SearchService, Secrets};
use hobha_tools::{Hit, Kind, SearXng, Tavily, ToText, WebSearch};
use tokio::task::spawn_blocking;
use tokio::time::timeout;

use crate::api::{App, Body, Done};
use crate::documents::Library;
use crate::problem::{Problem, Reason};
use crate::saved::{in_keychain, tidy_key};
use crate::wire::{DocumentView, LinkRequest, WebSearchRequest, WebSearchView};

/// The name of the key's entry in the keychain. The settings say whether there is one.
const TAVILY_KEY: &str = "tavily-key";
/// How long an agent waits for the keychain, which may ask the user something.
const KEYCHAIN: Duration = Duration::from_secs(20);

/// Looks up the service and its key anew for each search. So a change in Settings counts at once, and the key is
/// read only when it is needed.
pub struct ChosenSearch {
    pub store: Arc<dyn EventStore>,
    pub secrets: Arc<dyn Secrets>,
}

#[async_trait]
impl WebSearch for ChosenSearch {
    async fn search(&self, words: &str) -> Result<Vec<Hit>, String> {
        let settings = self.store.app_settings().await.map_err(|error| {
            eprintln!("The search service cannot be looked up: {error}");
            "Searching does not work now."
        })?;
        match settings.web_search {
            None => Err("The user has chosen no search service.".into()),
            Some(SearchService::Searxng { address }) => {
                let service = SearXng::new(&address);
                let service = service.ok_or("The address of SearXNG is not right.")?;
                service.search(words).await
            }
            Some(SearchService::Tavily) => {
                let service = Tavily::new(self.key().await?);
                let service = service.map_err(|_| "Tavily cannot be used on this computer.")?;
                service.search(words).await
            }
        }
    }
}

impl ChosenSearch {
    async fn key(&self) -> Result<String, String> {
        let secrets = self.secrets.clone();
        let reading = spawn_blocking(move || secrets.read(TAVILY_KEY));
        match timeout(KEYCHAIN, reading).await {
            Ok(Ok(Ok(Some(key)))) => Ok(key),
            Ok(Ok(Ok(None))) => {
                Err("The key for Tavily is missing. The user can add it in Settings.".into())
            }
            _ => Err("The keychain with the key for Tavily did not open.".into()),
        }
    }
}

/// Turns pages into text in the same way as files, in a process of its own.
pub struct PageReader(pub Arc<Library>);

#[async_trait]
impl ToText for PageReader {
    async fn text(&self, kind: Kind, bytes: Vec<u8>) -> Result<String, String> {
        let pages = self.0.read_page(kind, bytes).await?;
        let texts: Vec<String> = pages.into_iter().map(|page| page.text).collect();
        Ok(texts.join("\n\n"))
    }
}

/// A web page as a document. It is read once, now, and stays as it was.
pub async fn add_link(
    State(rooms): App,
    Body(LinkRequest { address }): Body<LinkRequest>,
) -> Result<(StatusCode, Json<DocumentView>), Problem> {
    let unreadable = |why: String| Problem::new(Reason::Unreadable, &why);
    let got = rooms.web.get(&address).await;
    let got = got.map_err(|why| unreadable(why.to_string()))?;
    // What the user wrote, and not the title, which the website could change into anything (SEC-03). What
    // comes after `?` may have a key in it, and every agent's provider is sent the name.
    let name = one_line(&address.replace('\0', ""));
    let name = name
        .split_once("://")
        .map_or(name.as_str(), |(_, rest)| rest);
    let name = name.split(['?', '#']).next().unwrap_or_default();
    let name = name.trim_end_matches('/').to_owned();
    let pages = rooms.library.read_page(got.kind, got.bytes.clone()).await;
    let pages = pages.map_err(unreadable)?;
    let added = rooms.library.add_page(name, got, &pages).await?;
    Ok((StatusCode::CREATED, Json(added)))
}

pub async fn read_web_search(State(rooms): App) -> Result<Json<WebSearchView>, Problem> {
    let settings = rooms.store.app_settings().await?;
    Ok(Json(WebSearchView {
        service: settings.web_search,
    }))
}

/// A key is kept only as long as its service is the chosen one.
pub async fn save_web_search(
    State(rooms): App,
    Body(WebSearchRequest { service, key }): Body<WebSearchRequest>,
) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let mut settings = rooms.store.app_settings().await?;
    let old = settings.web_search.clone();
    let had_key = old == Some(SearchService::Tavily);
    let mut key = tidy_key(key)?;
    let service = match service {
        Some(SearchService::Searxng { address }) => {
            let address = one_line(&address);
            if SearXng::new(&address).is_none() {
                return Err(Problem::new(
                    Reason::BadAddress,
                    "This address cannot be used. It should look like http://localhost:8080.",
                ));
            }
            Some(SearchService::Searxng { address })
        }
        Some(SearchService::Tavily) if key.is_none() && !had_key => {
            return Err(Problem::new(
                Reason::BadKey,
                "Tavily needs a key. You get one at tavily.com.",
            ));
        }
        other => other,
    };
    if service != Some(SearchService::Tavily) {
        key = None;
        if had_key {
            // First, so that the settings still point to a key that could not be deleted.
            in_keychain(&rooms, |secrets| secrets.delete(TAVILY_KEY)).await?;
        }
    }
    settings.web_search = service;
    rooms.store.save_app_settings(&settings).await?;
    if let Some(key) = key {
        let saved = in_keychain(&rooms, move |secrets| secrets.save(TAVILY_KEY, &key)).await;
        if saved.is_err() {
            settings.web_search = old;
            rooms.store.save_app_settings(&settings).await?;
        }
        saved?;
    }
    Ok(StatusCode::NO_CONTENT)
}
