use std::sync::Arc;

use async_trait::async_trait;
use hobha_mcp::{Connection, McpTool, Offered, Server, Source};
use hobha_tools::{Answer, GrantPolicy, Mode, Tool, ToolError};
use serde_json::{Value, json};

/// It always leads to the same server.
pub struct Fixed(pub Connection);

#[async_trait]
impl Source for Fixed {
    async fn connection(&self) -> Result<Connection, String> {
        Ok(self.0.clone())
    }
}

pub fn server(connection: Connection) -> Arc<Server> {
    Server::new(Arc::new(Fixed(connection)))
}

pub fn named(offered: &[Offered], name: &str) -> Offered {
    let found = offered.iter().find(|tool| tool.name == name);
    found.unwrap_or_else(|| panic!("no {name}")).clone()
}

/// Uses a tool as an agent does that has the permission.
pub async fn call(
    server: &Arc<Server>,
    approved: &Offered,
    input: Value,
) -> Result<String, ToolError> {
    let tool = McpTool::new("tea_tool".into(), approved.clone(), server.clone());
    assert!(tool.about().dangerous && tool.about().usual == Mode::Deny);
    let mut policy = GrantPolicy::default();
    policy.set("Sam", "tea_tool", Mode::Allow);
    let Answer::Granted(granted) = policy.check(&"Sam", "tea_tool", input) else {
        panic!("it was allowed");
    };
    tool.call(granted).await.map(|output| output.text)
}

pub fn say(text: &str) -> Value {
    json!({ "text": text })
}
