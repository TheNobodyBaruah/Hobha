//! What a tool is, and the list of those that can be used.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use crate::{Granted, Mode};

/// Something that a model can ask for.
#[async_trait]
pub trait Tool: Send + Sync {
    fn about(&self) -> &About;

    /// Dropping the future stops the work.
    async fn call(&self, granted: Granted) -> Result<Output, ToolError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct About {
    /// Models use this name: letters, digits, `_` and `-`, at most 64 of them.
    pub name: String,
    /// For the model. It is sent with every request, so it should be short.
    pub description: String,
    /// What the input looks like, as a JSON schema.
    pub input: Value,
    /// It can do harm, so it is denied until the user allows it, and they are told about the risk (TOOL-03).
    pub dangerous: bool,
    /// The mode that new agents begin with.
    pub usual: Mode,
    /// A call that takes longer is stopped (TOOL-09).
    pub time_limit: Duration,
}

/// What a tool gives back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    /// The places in files that the text is from, so that an answer can name them.
    pub places: Vec<Passage>,
}

/// A piece of a file. Its number is the name that an answer can use for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub number: u32,
    pub name: String,
    pub page: Option<u32>,
    pub text: String,
}

/// These texts are for the model, so that it can try something else.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("There is no tool with this name.")]
    Unknown,
    /// Only a mistake in the program can cause this.
    #[error("The permission is for another tool.")]
    WrongTool,
    #[error("The input is not right: {0}.")]
    BadInput(String),
    #[error("It took longer than {} seconds, and was stopped.", .0.as_secs())]
    TooSlow(Duration),
    #[error("{0}")]
    Failed(String),
}

impl Output {
    #[must_use]
    pub fn text(text: String) -> Output {
        Output {
            text,
            places: Vec::new(),
        }
    }
}

/// The tools that can be used now. Who may use them is up to the [`GrantPolicy`](crate::GrantPolicy).
#[derive(Clone, Default)]
pub struct Toolbox {
    tools: Vec<Arc<dyn Tool>>,
}

impl Toolbox {
    #[must_use]
    pub fn new(tools: Vec<Arc<dyn Tool>>) -> Toolbox {
        Toolbox { tools }
    }

    pub fn all(&self) -> impl Iterator<Item = &About> {
        self.tools.iter().map(|tool| tool.about())
    }

    pub async fn run(&self, granted: Granted) -> Result<Output, ToolError> {
        let mut tools = self.tools.iter();
        let tool = tools.find(|tool| tool.about().name == granted.tool());
        let tool = tool.ok_or(ToolError::Unknown)?;
        let limit = tool.about().time_limit;
        let result = tokio::time::timeout(limit, tool.call(granted)).await;
        result.unwrap_or(Err(ToolError::TooSlow(limit)))
    }
}
