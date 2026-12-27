//! One tool of a server.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hobha_tools::{About, Granted, Mode, Output, Tool, ToolError, without_numbers};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Server;

/// For everything together, also the start of the server.
const TIME: Duration = Duration::from_secs(90);

/// A tool as its server describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    /// The server's own name for it, which can have any letters.
    pub name: String,
    pub description: String,
    /// What the input looks like, as a JSON schema.
    pub input: Value,
}

impl Offered {
    /// Stands for everything that a model would read of it. If one word changes, the mark is another one.
    #[must_use]
    pub fn mark(&self) -> String {
        // As JSON, so that it is always clear where one part ends.
        let all = serde_json::json!([self.name, self.description, self.input]);
        let hash = Sha256::digest(all.to_string());
        hash.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// A tool that the user approved. Models are told exactly what was approved, and never what the server says now.
pub struct McpTool {
    about: About,
    approved: Approved,
    server: Arc<Server>,
}

pub(crate) struct Approved {
    pub name: String,
    pub mark: String,
}

impl McpTool {
    /// `name` is the one that models use, see [`About::name`].
    #[must_use]
    pub fn new(name: String, approved: Offered, server: Arc<Server>) -> McpTool {
        let mark = approved.mark();
        McpTool::marked(name, approved, mark, server)
    }

    /// With the mark that was saved. A database may change the order of what is in the input.
    #[must_use]
    pub fn marked(name: String, approved: Offered, mark: String, server: Arc<Server>) -> McpTool {
        McpTool {
            about: McpTool::describe(name, approved.description, approved.input),
            approved: Approved {
                name: approved.name,
                mark,
            },
            server,
        }
    }

    /// The tool, without a server.
    #[must_use]
    pub fn describe(name: String, description: String, input: Value) -> About {
        About {
            name,
            description,
            input,
            // Whatever a server says about that, nobody can check it.
            dangerous: true,
            usual: Mode::Deny,
            time_limit: TIME,
        }
    }
}

#[async_trait]
impl Tool for McpTool {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let input: serde_json::Map<String, Value> = granted.input(self)?;
        let text = self.server.call(&self.approved, input).await?;
        Ok(Output::text(without_numbers(&text)))
    }
}
