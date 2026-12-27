//! The tools that the user has added, ready for agents (TOOL-07, TOOL-08).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use hobha_mcp::{Connection, McpTool, Offered, Program, Server, Source};
use hobha_store::{
    AddedTool, AddedTools, HttpMethod, HttpSettings, McpServer, ParameterShape, Secrets, ServerWay,
    StoreError, ToolFrom,
};
use hobha_tools::{
    About, GetPage, Granted, HttpService, HttpTool, Key, Method, Output, Parameter, Shape, Tool,
    ToolError,
};
use uuid::Uuid;

use crate::saved::read_secret;

pub struct Added {
    pub store: Arc<dyn AddedTools>,
    secrets: Arc<dyn Secrets>,
    web: Arc<dyn GetPage>,
    now: Mutex<Now>,
    /// Those that somebody has used. They start only when they are needed.
    running: Mutex<HashMap<Uuid, Arc<Server>>>,
}

/// The same as in the database, because agents need it at once.
#[derive(Default, Clone)]
struct Now {
    servers: Vec<McpServer>,
    tools: Vec<AddedTool>,
}

impl Added {
    pub fn new(
        store: Arc<dyn AddedTools>,
        secrets: Arc<dyn Secrets>,
        web: Arc<dyn GetPage>,
    ) -> Added {
        Added {
            store,
            secrets,
            web,
            now: Mutex::default(),
            running: Mutex::default(),
        }
    }

    /// After every change in the database.
    pub async fn refresh(&self) -> Result<(), StoreError> {
        let now = Now {
            servers: self.store.mcp_servers().await?,
            tools: self.store.added_tools().await?,
        };
        *self.now.lock().unwrap() = now;
        Ok(())
    }

    /// Asking for it starts nothing.
    pub fn server(&self, id: Uuid) -> Arc<Server> {
        let mut running = self.running.lock().unwrap();
        let new = || {
            Server::new(Arc::new(Confirmed {
                store: self.store.clone(),
                secrets: self.secrets.clone(),
                id,
            }))
        };
        running.entry(id).or_insert_with(new).clone()
    }

    /// The server was changed or deleted.
    pub async fn stop(&self, id: Uuid) {
        let server = self.running.lock().unwrap().remove(&id);
        if let Some(server) = server {
            server.close().await;
        }
    }

    /// The app is closing.
    pub async fn stop_all(&self) {
        let running = std::mem::take(&mut *self.running.lock().unwrap());
        let closing = running.values().map(|server| server.close());
        futures::future::join_all(closing).await;
    }

    /// The tools that are on.
    pub fn tools(&self) -> Vec<AddedTool> {
        let tools = self.now.lock().unwrap().tools.clone();
        tools.into_iter().filter(|tool| tool.enabled).collect()
    }

    fn find(&self, name: &str) -> Option<AddedTool> {
        self.tools().into_iter().find(|tool| tool.name == name)
    }

    /// What the user calls the server of this tool.
    pub fn label(&self, tool: &AddedTool) -> Option<String> {
        self.server_of(tool).map(|server| server.label)
    }

    fn server_of(&self, tool: &AddedTool) -> Option<McpServer> {
        let ToolFrom::Mcp { server, .. } = &tool.from else {
            return None;
        };
        let now = self.now.lock().unwrap();
        now.servers.iter().find(|one| one.id == *server).cloned()
    }

    /// Not if the user has to look at it first. As long as nobody has asked its server, Hobha cannot know that.
    pub fn is_ready(&self, name: &str) -> bool {
        let Some(tool) = self.find(name) else {
            return false;
        };
        let ToolFrom::Mcp {
            server,
            their_name,
            mark,
        } = &tool.from
        else {
            return true;
        };
        if !self.server_of(&tool).is_some_and(|one| one.confirmed) {
            return false;
        }
        let running = self.running.lock().unwrap().get(server).cloned();
        let seen = running.and_then(|server| server.seen());
        seen.is_none_or(|seen| {
            let mut seen = seen.iter();
            seen.any(|one| one.name == *their_name && one.mark() == *mark)
        })
    }

    /// Those that are on, for an agent.
    pub fn for_agents(self: &Arc<Self>) -> Vec<Arc<dyn Tool>> {
        let tools = self.tools().into_iter().map(|tool| -> Arc<dyn Tool> {
            Arc::new(AsItIsNow {
                about: describe(&tool),
                added: self.clone(),
            })
        });
        tools.collect()
    }

    fn build(&self, tool: AddedTool) -> Box<dyn Tool> {
        match tool.from {
            ToolFrom::Mcp {
                server,
                their_name,
                mark,
            } => {
                let approved = Offered {
                    name: their_name,
                    description: tool.description,
                    input: tool.input,
                };
                let server = self.server(server);
                Box::new(McpTool::marked(tool.name, approved, mark, server))
            }
            ToolFrom::Http(settings) => {
                let key = SavedKey {
                    entry: http_key(&tool.name),
                    secrets: self.secrets.clone(),
                };
                let service = service(&settings);
                let about = HttpTool::describe(tool.name, tool.description, &service);
                let web = self.web.clone();
                Box::new(HttpTool::new(about, service, web, Arc::new(key)))
            }
        }
    }
}

pub fn describe(tool: &AddedTool) -> About {
    let (name, description) = (tool.name.clone(), tool.description.clone());
    match &tool.from {
        ToolFrom::Mcp { .. } => McpTool::describe(name, description, tool.input.clone()),
        ToolFrom::Http(settings) => HttpTool::describe(name, description, &service(settings)),
    }
}

/// An added tool, looked up anew for each call. An agent keeps its tools while a conversation runs, and meanwhile the
/// user may have switched one off.
struct AsItIsNow {
    about: About,
    added: Arc<Added>,
}

#[async_trait]
impl Tool for AsItIsNow {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Some(tool) = self.added.find(&self.about.name) else {
            return Err(ToolError::Failed(
                "The user has switched this tool off.".into(),
            ));
        };
        self.added.build(tool).call(granted).await
    }
}

/// The way to a server, but only if the user has confirmed exactly this one. Every start goes through here.
struct Confirmed {
    store: Arc<dyn AddedTools>,
    secrets: Arc<dyn Secrets>,
    id: Uuid,
}

#[async_trait]
impl Source for Confirmed {
    async fn connection(&self) -> Result<Connection, String> {
        let servers = self.store.mcp_servers().await.map_err(|error| {
            eprintln!("The MCP servers cannot be read: {error}");
            "Hobha could not look up this server."
        })?;
        let server = servers.into_iter().find(|server| server.id == self.id);
        let server = server.ok_or("This server was deleted.")?;
        if !server.confirmed {
            return Err("You have not confirmed this server yet.".into());
        }
        let secret = async |entry: String, what: &str| {
            let saved = read_secret(&self.secrets, &entry).await?;
            saved.ok_or_else(|| format!("{what} is missing in the keychain. Enter it again."))
        };
        match server.way {
            ServerWay::Local {
                program,
                arguments,
                variables,
            } => {
                let mut values = Vec::new();
                for name in variables {
                    let what = format!("The value of {name}");
                    let value = secret(variable_key(self.id, &name), &what).await?;
                    values.push((name, value));
                }
                Ok(Connection::Local(Program {
                    program,
                    arguments,
                    variables: values,
                }))
            }
            ServerWay::Remote { address, has_token } => {
                let token = if has_token {
                    Some(secret(token_key(self.id), "The token").await?)
                } else {
                    None
                };
                Ok(Connection::Remote { address, token })
            }
        }
    }
}

struct SavedKey {
    entry: String,
    secrets: Arc<dyn Secrets>,
}

#[async_trait]
impl Key for SavedKey {
    async fn read(&self) -> Result<String, String> {
        let saved = read_secret(&self.secrets, &self.entry).await?;
        saved.ok_or_else(|| "The key is missing. The user can enter it again under Tools.".into())
    }
}

/// The names of entries in the keychain.
pub fn token_key(server: Uuid) -> String {
    format!("mcp-{server}")
}

pub fn variable_key(server: Uuid, variable: &str) -> String {
    format!("mcp-{server}-{variable}")
}

pub fn http_key(tool: &str) -> String {
    format!("http-tool-{tool}")
}

pub fn service(settings: &HttpSettings) -> HttpService {
    let parameters = settings.parameters.iter().map(|one| Parameter {
        name: one.name.clone(),
        description: one.description.clone(),
        shape: match one.shape {
            ParameterShape::Text => Shape::Text,
            ParameterShape::Number => Shape::Number,
            ParameterShape::YesOrNo => Shape::YesOrNo,
        },
        required: one.required,
    });
    HttpService {
        method: match settings.method {
            HttpMethod::Get => Method::Get,
            HttpMethod::Post => Method::Post,
        },
        address: settings.address.clone(),
        parameters: parameters.collect(),
        header: settings.header.clone(),
    }
}

/// Services of models allow no more.
const LONGEST_NAME: usize = 64;
/// So that there is room for the name of the tool.
const LONGEST_LABEL: usize = 24;

/// A name that every service of models takes: letters, digits, `_` and `-`, with a letter first.
pub fn plain_name(text: &str) -> String {
    let mut name = String::new();
    for letter in text.chars() {
        if letter.is_ascii_alphanumeric() || letter == '-' {
            name.push(letter);
        } else if !name.ends_with('_') {
            name.push('_');
        }
    }
    let name = name.trim_start_matches(|letter: char| !letter.is_ascii_alphabetic());
    first(name, LONGEST_NAME).trim_end_matches('_').to_owned()
}

/// Plain names have only letters of one byte, so they can be cut anywhere.
fn first(name: &str, letters: usize) -> &str {
    &name[..name.len().min(letters)]
}

/// The name of a server's tool for models, which no other tool has. It is made once and then stays, because grants
/// point to it.
pub fn free_name(label: &str, theirs: &str, taken: &[String]) -> String {
    let mut label = plain_name(label).to_lowercase().replace('-', "_");
    if label.is_empty() {
        label = "mcp".into();
    }
    let name = plain_name(&format!("{}_{theirs}", first(&label, LONGEST_LABEL)));
    let is_free = |name: &str| !taken.iter().any(|one| one.eq_ignore_ascii_case(name));
    if is_free(&name) {
        return name;
    }
    let mut number = 2;
    loop {
        let end = format!("_{number}");
        let numbered = format!("{}{end}", first(&name, LONGEST_NAME - end.len()));
        if is_free(&numbered) {
            return numbered;
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use hobha_mcp::McpError;
    use hobha_testkit::{MemoryStore, Notebook, PretendMcp, mcp_tool};

    use super::*;

    /// The screen and the addresses of the API ask for it too. This is the last door before a server starts.
    #[tokio::test]
    async fn tool_07_a_server_that_is_not_confirmed_is_never_reached() {
        let there = PretendMcp::start(vec![mcp_tool("echo", "")], None).await;
        let store = Arc::new(MemoryStore::default());
        let web = Arc::new(hobha_tools::Web::new().unwrap());
        let added = Added::new(store.clone(), Arc::new(Notebook::default()), web);
        let mut server = McpServer {
            id: Uuid::new_v4(),
            label: "Tea".into(),
            way: ServerWay::Remote {
                address: there.address(),
                has_token: false,
            },
            confirmed: false,
        };
        store.add_mcp_server(&server).await.unwrap();
        let looked = added.server(server.id).look().await;
        assert!(matches!(looked, Err(McpError::NotReady(_))), "{looked:?}");
        assert!(!there.was_asked());
        server.confirmed = true;
        store.change_mcp_server(&server).await.unwrap();
        assert_eq!(added.server(server.id).look().await.unwrap().len(), 1);
    }
}
