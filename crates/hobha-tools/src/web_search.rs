//! Searches the web with the service that the user chose (TOOL-10).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use crate::parts::without_numbers;
use crate::{About, Granted, Mode, Output, Tool, ToolError};

pub const WEB_SEARCH: &str = "web_search";

/// How many results an agent gets, and how much of each, in letters.
pub(crate) const MOST_HITS: usize = 5;
const LONGEST: usize = 1500;

/// A search service.
#[async_trait]
pub trait WebSearch: Send + Sync {
    /// The best results, the best first. The error is for the model and the user.
    async fn search(&self, words: &str) -> Result<Vec<Hit>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub title: String,
    pub address: String,
    /// A piece of the page.
    pub text: String,
}

pub struct SearchTheWeb {
    about: About,
    service: Arc<dyn WebSearch>,
}

#[derive(Deserialize)]
struct Input {
    #[serde(alias = "search")]
    query: String,
}

impl SearchTheWeb {
    #[must_use]
    pub fn new(service: Arc<dyn WebSearch>) -> SearchTheWeb {
        SearchTheWeb {
            about: SearchTheWeb::describe(),
            service,
        }
    }

    #[must_use]
    pub fn describe() -> About {
        About {
            name: WEB_SEARCH.into(),
            description: "Searches the web. You get addresses and a piece of each page.".into(),
            input: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "What to search for" },
                },
                "required": ["query"],
            }),
            dangerous: false,
            usual: Mode::Ask,
            time_limit: Duration::from_secs(45),
        }
    }
}

#[async_trait]
impl Tool for SearchTheWeb {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Input { query } = granted.input(self)?;
        let query = query.trim();
        if query.is_empty() {
            return Err(ToolError::BadInput("query must not be empty".into()));
        }
        let hits = self.service.search(query).await;
        let hits = hits.map_err(ToolError::Failed)?;
        // Without numbers, because an answer names the pages of the user's files by a number.
        let hits = hits.iter().take(MOST_HITS).map(|hit| {
            let text: String = hit.text.chars().take(LONGEST).collect();
            without_numbers(&format!("{}\n{}\n{text}", hit.title, hit.address))
        });
        let hits: Vec<String> = hits.collect();
        if hits.is_empty() {
            return Ok(Output::text("Nothing was found.".into()));
        }
        Ok(Output::text(hits.join("\n\n")))
    }
}
