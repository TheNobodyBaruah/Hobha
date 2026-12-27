//! A server that is started when somebody needs it, and ended when nobody does.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use hobha_tools::ToolError;
use rmcp::ServiceError;
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock};
use serde_json::{Map, Value};
use tokio::time::{Instant, sleep, timeout};

use crate::connect::{Open, connect};
use crate::connection::Secrets;
use crate::tool::Approved;
use crate::{Connection, McpError, Offered};

/// A server that nobody has used for so long is ended.
const IDLE: Duration = Duration::from_secs(10 * 60);
/// What a server offers is compared again if the last time was longer ago.
const FRESH: Duration = Duration::from_secs(60);
/// How long a list of tools may take.
const LIST: Duration = Duration::from_secs(30);
/// How long a server gets to end by itself.
const END: Duration = Duration::from_secs(8);
const MOST_TOOLS: usize = 500;
const MOST_PAGES: usize = 20;

/// Knows how to reach the server. It is asked anew for each connection, because a key may have changed.
#[async_trait]
pub trait Source: Send + Sync {
    /// The error is for the user.
    async fn connection(&self) -> Result<Connection, String>;
}

pub struct Server {
    source: Arc<dyn Source>,
    open: tokio::sync::Mutex<Option<Arc<Used>>>,
    /// What it offered last.
    seen: Mutex<Option<Vec<Offered>>>,
}

/// An open connection, and when it was used last.
struct Used {
    open: Open,
    last: Mutex<Instant>,
    listed: Mutex<Instant>,
}

impl Server {
    #[must_use]
    pub fn new(source: Arc<dyn Source>) -> Arc<Server> {
        Arc::new(Server {
            source,
            open: tokio::sync::Mutex::new(None),
            seen: Mutex::new(None),
        })
    }

    /// What it offered last, if anybody has asked since the app began.
    #[must_use]
    pub fn seen(&self) -> Option<Vec<Offered>> {
        self.seen.lock().unwrap().clone()
    }

    /// Asks the server now, on a new connection.
    pub async fn look(self: &Arc<Self>) -> Result<Vec<Offered>, McpError> {
        self.close().await;
        self.connected().await?;
        Ok(self.seen().unwrap_or_default())
    }

    /// Ends the server, or only the connection if it runs elsewhere. The next use opens it again.
    pub async fn close(&self) {
        let used = self.open.lock().await.take();
        // If a tool still works, the connection ends as soon as that is given up.
        if let Some(used) = used.and_then(Arc::into_inner) {
            let mut client = used.open.client;
            let _ = client.close_with_timeout(END).await;
        }
    }

    async fn connected(self: &Arc<Self>) -> Result<Arc<Used>, McpError> {
        let mut open = self.open.lock().await;
        if let Some(used) = &*open
            && !used.open.client.is_closed()
            && !used.open.client.is_transport_closed()
        {
            *used.last.lock().unwrap() = Instant::now();
            return Ok(used.clone());
        }
        *open = None;
        let connection = self.source.connection().await;
        let connection = connection.map_err(McpError::NotReady)?;
        let now = Instant::now();
        let used = Arc::new(Used {
            open: connect(&connection).await?,
            last: Mutex::new(now),
            listed: Mutex::new(now),
        });
        self.list(&used).await?;
        *open = Some(used.clone());
        self.end_when_idle();
        Ok(used)
    }

    async fn list(&self, used: &Used) -> Result<(), McpError> {
        used.open.changed.store(false, Ordering::Relaxed);
        let client = &used.open.client;
        client.clear_response_cache().await;
        let listing = timeout(LIST, client.list_all_tools_with_max_pages(MOST_PAGES)).await;
        let listing = listing.map_err(|_| McpError::TooSlow(LIST))?;
        let listing =
            listing.map_err(|_| McpError::NoServer("It did not say which tools it has.".into()))?;
        let secrets = &used.open.secrets;
        let mut offered: Vec<Offered> = Vec::new();
        for tool in listing.items.into_iter().take(MOST_TOOLS) {
            let mut input = tool.input_schema.as_ref().clone();
            // The rules of MCP ask for it, and the services of models refuse a tool without it.
            input.insert("type".into(), "object".into());
            let description = tool
                .description
                .unwrap_or_default()
                .trim()
                .replace('\0', "");
            let tool = Offered {
                name: tool.name.into_owned(),
                description: secrets.hide(description),
                input: input.into(),
            };
            let is_new = offered.iter().all(|other| other.name != tool.name);
            if is_new && is_usable(&tool, secrets) {
                offered.push(tool);
            }
        }
        *self.seen.lock().unwrap() = Some(offered);
        *used.listed.lock().unwrap() = Instant::now();
        Ok(())
    }

    /// Uses a tool, if it is still the one that the user approved.
    pub(crate) async fn call(
        self: &Arc<Self>,
        approved: &Approved,
        input: Map<String, Value>,
    ) -> Result<String, ToolError> {
        // The details could be from the server itself, so only the user sees them.
        let broken = |_: McpError| {
            ToolError::Failed(
                "The server of this tool does not work now. The user can see why under Tools."
                    .into(),
            )
        };
        let used = self.connected().await.map_err(broken)?;
        let is_old = used.listed.lock().unwrap().elapsed() > FRESH;
        if is_old || used.open.changed.load(Ordering::Relaxed) {
            self.list(&used).await.map_err(broken)?;
        }
        let seen = self.seen().unwrap_or_default();
        let now = seen.iter().find(|tool| tool.name == approved.name);
        if now.is_none_or(|now| now.mark() != approved.mark) {
            return Err(ToolError::Failed(
                "The server has changed this tool. It does not work until the user approves it again under Tools.".into(),
            ));
        }
        let params = CallToolRequestParams::new(approved.name.clone()).with_arguments(input);
        let result = used.open.client.call_tool(params).await;
        *used.last.lock().unwrap() = Instant::now();
        let hide = |words: String| ToolError::Failed(used.open.secrets.hide(words));
        let result = result.map_err(|error| match error {
            ServiceError::McpError(error) => hide(error.message.into_owned()),
            _ => hide("The server gave no answer that Hobha can use.".into()),
        })?;
        let failed = result.is_error == Some(true);
        let text = text_of(result);
        if failed {
            return Err(hide(text));
        }
        Ok(used.open.secrets.hide(text))
    }

    fn end_when_idle(self: &Arc<Self>) {
        // Not a real `Arc`, or the server would stay in memory because of this task alone.
        let server = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                sleep(IDLE / 10).await;
                let Some(server) = server.upgrade() else {
                    return;
                };
                let idle = match &*server.open.lock().await {
                    None => return,
                    // Somebody else holds it as long as a tool works.
                    Some(used) => {
                        Arc::strong_count(used) == 1 && used.last.lock().unwrap().elapsed() > IDLE
                    }
                };
                if idle {
                    server.close().await;
                    return;
                }
            }
        });
    }
}

/// Postgres refuses the invisible zero, also inside of JSON. And a key must never be saved there (SEC-01).
fn is_usable(tool: &Offered, secrets: &Secrets) -> bool {
    let input = tool.input.to_string();
    let letters = tool.name.chars().count();
    (1..=128).contains(&letters)
        && !tool.name.contains(char::is_control)
        && !input.contains("\\u0000")
        && !secrets.are_in(&tool.name)
        && !secrets.are_in(&input)
}

/// Only text goes to models.
fn text_of(result: CallToolResult) -> String {
    let mut texts = Vec::new();
    let mut left_out = Vec::new();
    for block in result.content {
        match block {
            ContentBlock::Text(text) => texts.push(text.text),
            ContentBlock::Image(_) => left_out.push("a picture"),
            ContentBlock::Audio(_) => left_out.push("a sound"),
            ContentBlock::ResourceLink(link) => texts.push(link.uri),
            _ => left_out.push("a file"),
        }
    }
    if texts.is_empty()
        && let Some(data) = result.structured_content
    {
        texts.push(data.to_string());
    }
    if !left_out.is_empty() {
        let what = left_out.join(", ");
        texts.push(format!("(Also {what}, which cannot be shown here.)"));
    }
    texts.join("\n\n")
}
