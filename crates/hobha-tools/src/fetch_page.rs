//! Reads a page of the internet (TOOL-01, SEC-04).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::parts::{part, without_numbers};
use crate::read_document::page_number;
use crate::{About, GetPage, Granted, Kind, Mode, Output, Tool, ToolError};

pub const FETCH_PAGE: &str = "fetch_page";

/// Whatever turns a page into plain text. The error is for the model.
#[async_trait]
pub trait ToText: Send + Sync {
    async fn text(&self, kind: Kind, bytes: Vec<u8>) -> Result<String, String>;
}

pub struct FetchPage {
    about: About,
    web: Arc<dyn GetPage>,
    reader: Arc<dyn ToText>,
}

#[derive(Deserialize)]
struct Input {
    #[serde(alias = "address")]
    url: String,
    #[serde(default)]
    page: Value,
}

impl FetchPage {
    #[must_use]
    pub fn new(web: Arc<dyn GetPage>, reader: Arc<dyn ToText>) -> FetchPage {
        FetchPage {
            about: FetchPage::describe(),
            web,
            reader,
        }
    }

    #[must_use]
    pub fn describe() -> About {
        About {
            name: FETCH_PAGE.into(),
            description: "Reads a web page or a PDF from the internet. Long ones come in pages."
                .into(),
            input: json!({
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "The whole address" },
                    "page": { "type": "integer", "description": "Which page of a long text, 1 at first" },
                },
                "required": ["url"],
            }),
            dangerous: false,
            usual: Mode::Ask,
            time_limit: Duration::from_secs(60),
        }
    }
}

#[async_trait]
impl Tool for FetchPage {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Input { url, page } = granted.input(self)?;
        let page = page_number(&page)?;
        let got = self.web.get(&url).await;
        let got = got.map_err(|why| ToolError::Failed(why.to_string()))?;
        let text = self.reader.text(got.kind, got.bytes).await;
        let text = without_numbers(&text.map_err(ToolError::Failed)?);
        part(&got.address, &text, page).map(Output::text)
    }
}
