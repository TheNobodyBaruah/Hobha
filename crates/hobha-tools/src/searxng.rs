//! SearXNG, a search service that the user runs themselves: <https://docs.searxng.org>. Its address may well be a
//! private one. That is all right, because only the user can set it, and never an agent.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, redirect};
use serde::Deserialize;
use url::Url;

use crate::web::{body, reason};
use crate::{Hit, WebSearch};

const TIME: Duration = Duration::from_secs(30);
const MOST_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug)]
pub struct SearXng {
    client: Client,
    address: Url,
}

#[derive(Deserialize)]
struct Answer {
    results: Vec<Found>,
}

#[derive(Deserialize)]
struct Found {
    url: Option<String>,
    title: Option<String>,
    content: Option<String>,
}

impl SearXng {
    /// `None` if this is not the address of a website.
    #[must_use]
    pub fn new(address: &str) -> Option<SearXng> {
        let mut address = Url::parse(address.trim()).ok()?;
        let plain = address.username().is_empty() && address.password().is_none();
        let plain = plain && address.query().is_none() && address.fragment().is_none();
        if !matches!(address.scheme(), "http" | "https") || !address.has_host() || !plain {
            return None;
        }
        // It may be in a folder, and people copy the address of the search page too.
        let folder = address.path().trim_end_matches('/');
        let folder = folder.strip_suffix("/search").unwrap_or(folder).to_owned();
        address.set_path(&format!("{folder}/search"));
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .timeout(TIME)
            .build();
        Some(SearXng {
            client: client.ok()?,
            address,
        })
    }
}

#[async_trait]
impl WebSearch for SearXng {
    async fn search(&self, words: &str) -> Result<Vec<Hit>, String> {
        let mut address = self.address.clone();
        address
            .query_pairs_mut()
            .append_pair("q", words)
            .append_pair("format", "json");
        let broken = "SearXNG gave an answer that cannot be read.";
        let response = self.client.get(address).send().await;
        let response =
            response.map_err(|error| format!("SearXNG does not work now. {}", reason(&error)))?;
        match response.status().as_u16() {
            200 => {}
            403 => {
                return Err("SearXNG refused this. In its settings.yml, \"json\" has to be one of the formats \
                            under \"search\"."
                    .into());
            }
            429 => return Err("SearXNG was asked too often. Try again in a minute.".into()),
            300..400 => {
                return Err("SearXNG has another address than the one in Settings.".into());
            }
            other => return Err(format!("SearXNG does not work now (error {other}).")),
        }
        let answer = body(response, MOST_BYTES).await;
        let answer = answer.map_err(|_| broken.to_owned())?;
        let answer: Answer = serde_json::from_slice(&answer).map_err(|_| broken.to_owned())?;
        let hits = answer.results.into_iter().filter_map(|found| {
            Some(Hit {
                address: found.url?,
                title: found.title.unwrap_or_default(),
                text: found.content.unwrap_or_default(),
            })
        });
        Ok(hits.collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::web::tests::{answer, server};

    async fn search(reply: Vec<u8>) -> (Result<Vec<Hit>, String>, String) {
        let (there, asked) = server([127, 0, 0, 1], vec![reply]).await;
        let searxng = SearXng::new(&format!("http://{there}/sub/")).unwrap();
        let found = searxng.search("green & tea").await;
        (found, asked.await.unwrap().remove(0))
    }

    #[tokio::test]
    async fn tool_10_searxng_searches() {
        let reply = json!({ "query": "tea", "results": [
            { "url": "https://tea.example/", "title": "Tea", "content": "Tea is old.", "engine": "x" },
            { "title": "without an address" },
            { "url": "https://more.example/", "title": null, "content": null },
        ] });
        let (found, asked) = search(answer("200 OK", "", reply.to_string().as_bytes())).await;
        let found = found.unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].title, "Tea");
        assert_eq!(found[1].address, "https://more.example/");
        assert!(
            asked.starts_with("GET /sub/search?q=green+%26+tea&format=json "),
            "{asked}"
        );
    }

    #[tokio::test]
    async fn tool_10_searxng_says_what_is_wrong() {
        for (status, word) in [
            ("403 Forbidden", "settings.yml"),
            ("429 Too Many Requests", "minute"),
            ("301 Moved", "another address"),
            ("502 Oh", "502"),
            ("200 OK", "cannot be read"),
        ] {
            let (found, _) = search(answer(status, "", b"<html>")).await;
            let why = found.unwrap_err();
            assert!(why.contains(word), "{why}");
        }
    }

    #[test]
    fn tool_10_the_address_of_searxng_is_checked() {
        for good in [
            "http://localhost:8080",
            "http://192.168.1.5/",
            "https://search.example/sub/search",
        ] {
            assert!(
                SearXng::new(good)
                    .unwrap()
                    .address
                    .path()
                    .ends_with("/search")
            );
        }
        for bad in [
            "",
            "localhost:8080",
            "file:///etc",
            "http://",
            "http://a:b@example.com",
            "http://example.com/?q=1",
        ] {
            assert!(SearXng::new(bad).is_none(), "{bad}");
        }
    }
}
