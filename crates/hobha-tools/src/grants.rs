//! Who may use which tool (TOOL-02, TOOL-04).
//!
//! [`Tool::call`](crate::Tool::call) needs a [`Granted`], and only a [`GrantPolicy`] can make one. So code that
//! forgets to ask for permission does not compile:
//!
//! ```compile_fail,E0451
//! // The fields are private, so nobody outside of this file can fill them in.
//! let granted = hobha_tools::Granted { tool: "bash".into(), input: serde_json::json!({}) };
//! ```
//!
//! ```compile_fail,E0599
//! // A permission is used up by the call. It cannot be copied for another one.
//! fn twice(granted: hobha_tools::Granted) -> hobha_tools::Granted {
//!     granted.clone()
//! }
//! ```

use std::collections::HashMap;
use std::hash::Hash;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Tool, ToolError};

/// What an agent may do with a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Allow,
    /// The user is asked before each call.
    Ask,
    Deny,
}

/// The permission for one call of one tool with exactly this input.
#[derive(Debug, PartialEq)]
pub struct Granted {
    tool: String,
    input: Value,
}

/// A call that the user has to decide about.
#[derive(Debug, PartialEq)]
pub struct Question<Agent> {
    agent: Agent,
    tool: String,
    input: Value,
}

#[derive(Debug, PartialEq)]
pub enum Answer<Agent> {
    Granted(Granted),
    Ask(Question<Agent>),
    Refused,
}

/// Every grant there is. What is not in here is denied.
#[derive(Debug, Clone)]
pub struct GrantPolicy<Agent> {
    modes: HashMap<Agent, HashMap<String, Mode>>,
}

impl<Agent> Default for GrantPolicy<Agent> {
    fn default() -> Self {
        GrantPolicy {
            modes: HashMap::new(),
        }
    }
}

impl<Agent: Eq + Hash + Clone> GrantPolicy<Agent> {
    pub fn set(&mut self, agent: Agent, tool: &str, mode: Mode) {
        let tools = self.modes.entry(agent).or_default();
        tools.insert(tool.to_owned(), mode);
    }

    #[must_use]
    pub fn mode(&self, agent: &Agent, tool: &str) -> Mode {
        let mode = self.modes.get(agent).and_then(|tools| tools.get(tool));
        mode.copied().unwrap_or(Mode::Deny)
    }

    /// May this agent use this tool with this input?
    #[must_use]
    pub fn check(&self, agent: &Agent, tool: &str, input: Value) -> Answer<Agent> {
        let tool_name = tool.to_owned();
        match self.mode(agent, tool) {
            Mode::Allow => Answer::Granted(Granted {
                tool: tool_name,
                input,
            }),
            Mode::Ask => Answer::Ask(Question {
                agent: agent.clone(),
                tool: tool_name,
                input,
            }),
            Mode::Deny => Answer::Refused,
        }
    }

    /// The user allowed it. `None` if the tool has been denied since the question was asked.
    #[must_use]
    pub fn user_said_yes(&self, question: Question<Agent>) -> Option<Granted> {
        let still_possible = self.mode(&question.agent, &question.tool) != Mode::Deny;
        still_possible.then_some(Granted {
            tool: question.tool,
            input: question.input,
        })
    }
}

impl Granted {
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// What `tool` was called with. This uses the permission up, and fails if it is for another tool.
    pub fn input<Input: DeserializeOwned>(self, tool: &dyn Tool) -> Result<Input, ToolError> {
        if tool.about().name != self.tool {
            return Err(ToolError::WrongTool);
        }
        serde_json::from_value(self.input).map_err(|error| ToolError::BadInput(error.to_string()))
    }
}
