//! Tavily, a search service for programs. It needs a key: <https://docs.tavily.com>.

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, redirect};
use serde::Deserialize;
use serde_json::json;

use crate::web::{body, reason};
use crate::web_search::MOST_HITS;
use crate::{Hit, WebSearch};

const ADDRESS: &str = "https://api.tavily.com";
const TIME: Duration = Duration::from_secs(30);
/// Five results have a few thousand bytes.
const MOST_BYTES: usize = 2 * 1024 * 1024;

pub struct Tavily {
    client: Client,
    key: String,
    address: String,
}

/// Without the key.
impl fmt::Debug for Tavily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tavily")
    }
}

#[derive(Deserialize)]
struct Answer {
    results: Vec<Found>,
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    title: String,
    url: String,
    #[serde(default)]
    content: String,
}

impl Tavily {
    pub fn new(key: String) -> Result<Tavily, reqwest::Error> {
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .timeout(TIME)
            .build()?;
        Ok(Tavily {
            client,
            key,
            address: ADDRESS.into(),
        })
    }
}

#[async_trait]
impl WebSearch for Tavily {
    async fn search(&self, words: &str) -> Result<Vec<Hit>, String> {
        let request = self
            .client
            .post(format!("{}/search", self.address))
            .bearer_auth(&self.key)
            // "basic" costs one credit. Both are the usual ones today, but that has changed before.
            .json(&json!({ "query": words, "search_depth": "basic", "max_results": MOST_HITS }));
        let broken = "Tavily gave an answer that cannot be read.";
        let response = request.send().await;
        let response =
            response.map_err(|error| format!("Tavily does not work now. {}", reason(&error)))?;
        // The service's own words could be anything, so they are not repeated.
        match response.status().as_u16() {
            200 => {}
            401 | 403 => {
                return Err("Tavily refused the key. The user can change it in Settings.".into());
            }
            429 => return Err("Tavily was asked too often. Try again in a minute.".into()),
            432 | 433 => {
                return Err("All searches of this Tavily account are used up for now.".into());
            }
            other => return Err(format!("Tavily does not work now (error {other}).")),
        }
        let answer = body(response, MOST_BYTES).await;
        let answer = answer.map_err(|_| broken.to_owned())?;
        let answer: Answer = serde_json::from_slice(&answer).map_err(|_| broken.to_owned())?;
        let hits = answer.results.into_iter().map(|found| Hit {
            title: found.title,
            address: found.url,
            text: found.content,
        });
        Ok(hits.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::tests::{answer, server};

    async fn search(reply: Vec<u8>) -> (Result<Vec<Hit>, String>, String) {
        let (there, asked) = server([127, 0, 0, 1], vec![reply]).await;
        let tavily = Tavily {
            address: format!("http://{there}"),
            ..Tavily::new("tvly-secret".into()).unwrap()
        };
        let found = tavily.search("green \"tea\"").await;
        (found, asked.await.unwrap().remove(0))
    }

    #[tokio::test]
    async fn tool_10_tavily_searches() {
        let reply = json!({ "query": "tea", "answer": null, "images": [], "response_time": 1.2,
            "results": [
                { "title": "Tea", "url": "https://tea.example/", "content": "Tea is old.", "score": 0.9, "raw_content": null },
                { "url": "https://more.example/" },
            ] });
        let (found, asked) = search(answer("200 OK", "", reply.to_string().as_bytes())).await;
        let hit = |title: &str, address: &str, text: &str| Hit {
            title: title.into(),
            address: address.into(),
            text: text.into(),
        };
        let expected = [
            hit("Tea", "https://tea.example/", "Tea is old."),
            hit("", "https://more.example/", ""),
        ];
        assert_eq!(found.unwrap(), expected);
        assert!(asked.starts_with("POST /search "));
        assert!(
            asked
                .to_lowercase()
                .contains("authorization: bearer tvly-secret")
        );
        let sent: serde_json::Value =
            serde_json::from_str(asked.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            sent,
            json!({ "query": "green \"tea\"", "search_depth": "basic", "max_results": 5 })
        );
    }

    /// SEC-01: neither the key nor what the service says about it is repeated.
    #[tokio::test]
    async fn tool_10_tavily_says_what_is_wrong() {
        for (status, word) in [
            ("401 Unauthorized", "key"),
            ("429 Too Many Requests", "minute"),
            ("432 Limit", "used up"),
            ("433 Limit", "used up"),
            ("500 Oh", "500"),
            ("302 Found", "302"),
            ("200 OK", "cannot be read"),
        ] {
            let body = b"your key tvly-secret is wrong";
            let (found, _) =
                search(answer(status, "Location: http://127.0.0.1:9/\r\n", body)).await;
            let why = found.unwrap_err();
            assert!(why.contains(word) && !why.contains("tvly"), "{why}");
        }
        let tavily = Tavily::new("tvly-secret".into()).unwrap();
        assert_eq!(format!("{tavily:?}"), "Tavily");
    }
}
