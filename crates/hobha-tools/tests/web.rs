//! `fetch_page` and `web_search`, without any network.

mod common;

use std::sync::Arc;

use async_trait::async_trait;
use common::call;
use hobha_tools::{
    Ask, Download, FetchPage, GetPage, Hit, Kind, Mode, Reply, SearchTheWeb, ToText, ToolError,
    WebError, WebSearch,
};
use serde_json::json;

struct Pretend;

#[async_trait]
impl GetPage for Pretend {
    async fn get(&self, address: &str) -> Result<Download, WebError> {
        if address.contains("192.168") {
            return Err(WebError::Blocked);
        }
        Ok(Download {
            address: format!("{address}/after"),
            kind: Kind::Html,
            bytes: b"Tea is old.[3]".to_vec(),
        })
    }

    async fn ask(&self, _: Ask) -> Result<Reply, WebError> {
        Err(WebError::Unreachable)
    }
}

#[async_trait]
impl ToText for Pretend {
    async fn text(&self, kind: Kind, bytes: Vec<u8>) -> Result<String, String> {
        assert_eq!(kind, Kind::Html);
        Ok(String::from_utf8(bytes).unwrap())
    }
}

#[async_trait]
impl WebSearch for Pretend {
    async fn search(&self, words: &str) -> Result<Vec<Hit>, String> {
        let hit = |n: usize| Hit {
            title: format!("Page {n}"),
            address: format!("https://example.com/{n}"),
            text: "Old tea [1]. ".repeat(1000),
        };
        match words {
            "nothing" => Ok(Vec::new()),
            "broken" => Err("The service is closed.".into()),
            _ => Ok((1..=9).map(hit).collect()),
        }
    }
}

#[tokio::test]
async fn tool_01_fetch_page_gives_the_text_and_the_last_address() {
    let tool = FetchPage::new(Arc::new(Pretend), Arc::new(Pretend));
    let output = call(&tool, json!({ "url": "https://tea.example", "page": 1 })).await;
    let output = output.unwrap();
    // The footnote must not look like a page of the user's files.
    assert_eq!(output.text, "https://tea.example/after:\n\nTea is old.(3)");
    assert!(output.places.is_empty());
    let refused = call(&tool, json!({ "url": "http://192.168.1.1" })).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused, ToolError::Failed(WebError::Blocked.to_string()));
    assert_eq!(FetchPage::describe().usual, Mode::Ask);
}

#[tokio::test]
async fn tool_10_web_search_gives_five_short_results() {
    let tool = SearchTheWeb::new(Arc::new(Pretend));
    let text = call(&tool, json!({ "query": "tea" })).await.unwrap().text;
    assert!(text.starts_with("Page 1\nhttps://example.com/1\nOld tea (1)."));
    assert!(text.contains("Page 5") && !text.contains("Page 6"));
    assert!(text.len() < 10_000 && !text.contains("[1]"));
    let nothing = call(&tool, json!({ "query": "nothing" })).await.unwrap();
    assert_eq!(nothing.text, "Nothing was found.");
    let broken = call(&tool, json!({ "query": "broken" })).await.unwrap_err();
    assert_eq!(broken.to_string(), "The service is closed.");
    assert!(call(&tool, json!({ "query": " " })).await.is_err());
    assert_eq!(SearchTheWeb::describe().usual, Mode::Ask);
}
