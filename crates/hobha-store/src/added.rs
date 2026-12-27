//! Tools that the user has added: MCP servers with their tools, and HTTP tools (TOOL-07, TOOL-08).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use crate::StoreError;

/// Where they are kept. Changing or deleting one that is not there gives [`StoreError::NotFound`].
#[async_trait]
pub trait AddedTools: Send + Sync {
    /// Oldest first.
    async fn mcp_servers(&self) -> Result<Vec<McpServer>, StoreError>;
    async fn add_mcp_server(&self, server: &McpServer) -> Result<(), StoreError>;
    async fn change_mcp_server(&self, server: &McpServer) -> Result<(), StoreError>;
    /// Its tools go with it.
    async fn delete_mcp_server(&self, id: Uuid) -> Result<(), StoreError>;

    /// Oldest first.
    async fn added_tools(&self) -> Result<Vec<AddedTool>, StoreError>;
    /// The names of tools that are gone, in alphabetical order.
    async fn deleted_tools(&self) -> Result<Vec<String>, StoreError>;
    /// A name that any other tool has, or had before it was deleted, gives [`StoreError::NameTaken`].
    async fn add_tool(&self, tool: &AddedTool) -> Result<(), StoreError>;
    async fn change_tool(&self, tool: &AddedTool) -> Result<(), StoreError>;
    async fn delete_tool(&self, name: &str) -> Result<(), StoreError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub id: Uuid,
    pub label: String,
    pub way: ServerWay,
    /// The user has confirmed exactly this way. Before that, nothing is started or asked.
    pub confirmed: bool,
}

/// How a server is reached. Secrets are only in the keychain (SEC-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum ServerWay {
    /// A program on this computer. It can do everything that the user can do.
    Local {
        program: String,
        arguments: Vec<String>,
        /// The names of variables that it finds in its environment. Their values are secrets.
        variables: Vec<String>,
    },
    Remote {
        address: String,
        has_token: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddedTool {
    /// The one that models use. No other tool has it.
    pub name: String,
    /// What models are told about it. For a tool of an MCP server, the user has approved this and the input.
    pub description: String,
    /// What the input looks like, as a JSON schema.
    pub input: Value,
    /// If not, nobody can use it now.
    pub enabled: bool,
    pub from: ToolFrom,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolFrom {
    Mcp {
        server: Uuid,
        /// The server's own name for it.
        their_name: String,
        /// Stands for exactly what the user has approved.
        mark: String,
    },
    Http(HttpSettings),
}

/// What an HTTP tool asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HttpSettings {
    pub method: HttpMethod,
    /// Such as `https://api.example.com/weather/{city}`.
    pub address: String,
    pub parameters: Vec<HttpParameter>,
    /// The name of a header that carries a key, such as `Authorization`. The key is only in the keychain.
    pub header: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum HttpMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HttpParameter {
    pub name: String,
    pub description: String,
    pub shape: ParameterShape,
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ParameterShape {
    Text,
    Number,
    YesOrNo,
}
