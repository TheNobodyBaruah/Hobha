//! The tools that agents can be allowed to use, and the user's answers (PRD section 7.5).
//!
//! No address runs a tool. Only the actor does that, for a model that asked and has the permission.

use std::sync::Arc;

use async_trait::async_trait;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hobha_domain::{AgentId, Event, EventPayload, GrantMode, Grants, Seq, SessionId, SessionKind};
use hobha_orchestrator::{FIRE_AT, Tools};
use hobha_sandbox::{BASH, Bash};
use hobha_store::{AddedTools, EventStore, NewSession, Secrets, StoreError, ToolRow};
use hobha_tools::{
    About, FETCH_PAGE, FetchPage, GetPage, Mode, Passage, READ_DOCUMENT, ReadDocument,
    SearchTheWeb, Shelf, Tool, Toolbox, UsersFiles, WEB_SEARCH, WRITE_FILE, WriteFile,
};
use uuid::Uuid;

use crate::added::{Added, describe};
use crate::api::{App, Body, Done, Id};
use crate::commands::Commands;
use crate::documents::Library;
use crate::problem::{Problem, Reason};
use crate::recall::{RECALL, Recall, something_is_gone};
use crate::web::{ChosenSearch, PageReader};
use crate::wire::{ApprovalRequest, GrantRequest, ToolSource, ToolView};
use crate::workspaces::Workspaces;

/// Everything an agent may get, whatever the conversation is about.
pub struct BuiltIn {
    pub store: Arc<dyn EventStore>,
    pub library: Arc<Library>,
    pub workspaces: Workspaces,
    pub web: Arc<dyn GetPage>,
    pub secrets: Arc<dyn Secrets>,
    pub added: Arc<Added>,
    pub commands: Arc<Commands>,
}

/// Those that Hobha itself has.
pub fn own() -> Vec<About> {
    vec![
        ReadDocument::about_files(&[]),
        Recall::describe(),
        SearchTheWeb::describe(),
        FetchPage::describe(),
        WriteFile::describe(),
        Bash::describe(),
    ]
}

/// An added tool cannot have one of these names.
pub async fn taken_names(store: &dyn AddedTools) -> Result<Vec<String>, StoreError> {
    let mut names = store.deleted_tools().await?;
    names.extend(store.added_tools().await?.into_iter().map(|tool| tool.name));
    names.extend(own().into_iter().map(|tool| tool.name));
    names.push(FIRE_AT.to_owned()); // an action of the conversation (ELM-02)
    Ok(names)
}

/// Has the user chosen a search service?
async fn can_search(store: &dyn EventStore) -> bool {
    let settings = store.app_settings().await;
    settings.is_ok_and(|settings| settings.web_search.is_some())
}

#[async_trait]
impl Tools for BuiltIn {
    fn known(&self) -> Vec<About> {
        let added = self.added.tools();
        own()
            .into_iter()
            .chain(added.iter().map(describe))
            .collect()
    }

    async fn toolbox(&self, setup: &NewSession, agent: AgentId) -> Toolbox {
        let files = self.library.files(&setup.documents).await;
        let files = files.unwrap_or_else(|error| {
            eprintln!("The files of a conversation cannot be read: {error}");
            Vec::new()
        });
        let names: Vec<String> = files.iter().map(|file| file.name.clone()).collect();
        let shelf = OpenFiles {
            library: self.library.clone(),
            documents: setup.documents.clone(),
        };
        let workspace = self.workspaces.of(setup.id);
        let users = UsersFiles::new(&names);
        let mut agents = setup.agents.iter();
        let grant = agents.find(|one| one.id == agent);
        let grant = grant.and_then(|agent| agent.grants.get(BASH));
        if grant.is_some_and(|mode| *mode != GrantMode::Deny) {
            self.commands.look_if_needed().await;
        }
        let mut tools: Vec<Arc<dyn Tool>> = vec![
            Arc::new(ReadDocument::new(files, Arc::new(shelf), workspace.clone())),
            Arc::new(Recall::new(
                self.store.clone(),
                self.library.clone(),
                setup,
                agent,
            )),
            Arc::new(WriteFile::new(workspace.clone(), users.clone())),
            Arc::new(Bash::new(self.commands.clone(), workspace, users)),
            Arc::new(FetchPage::new(
                self.web.clone(),
                Arc::new(PageReader(self.library.clone())),
            )),
        ];
        if can_search(&*self.store).await {
            let service = ChosenSearch {
                store: self.store.clone(),
                secrets: self.secrets.clone(),
            };
            tools.push(Arc::new(SearchTheWeb::new(Arc::new(service))));
        }
        tools.extend(self.added.for_agents());
        Toolbox::new(tools)
    }

    fn has_a_use(&self, tool: &str, setup: &NewSession, events: &[Event]) -> bool {
        match tool {
            READ_DOCUMENT => !setup.documents.is_empty() || something_was_written(events),
            // In an after-talk only the user turns it on, and they know why.
            RECALL => setup.kind == SessionKind::Aftertalk || something_is_gone(events),
            WEB_SEARCH | FETCH_PAGE | WRITE_FILE => true,
            BASH => self.commands.are_ready(),
            added => self.added.is_ready(added),
        }
    }
}

fn something_was_written(events: &[Event]) -> bool {
    let mut writing = Vec::new();
    events.iter().any(|event| {
        match &event.payload {
            EventPayload::ToolCallRequested { tool, .. } if tool == WRITE_FILE || tool == BASH => {
                writing.push(event.seq);
            }
            EventPayload::ToolCallFinished { call, failed, .. } => {
                return !failed && writing.contains(call);
            }
            _ => {}
        }
        false
    })
}

/// The files of one conversation. An agent cannot reach any others, whatever it asks for.
struct OpenFiles {
    library: Arc<Library>,
    documents: Vec<Uuid>,
}

/// The details of an error are for developers, and stay out of what a model reads.
const UNREADABLE: &str = "The files cannot be read now.";

#[async_trait]
impl Shelf for OpenFiles {
    async fn read(&self, file: usize, page: u32) -> Result<Vec<Passage>, String> {
        let found = self.library.page(&self.documents, file, page).await;
        found.map_err(|error| {
            eprintln!("A page cannot be read: {error}");
            UNREADABLE.to_owned()
        })
    }

    async fn search(&self, words: &str) -> Result<Vec<Passage>, String> {
        let found = self.library.passages(&self.documents, words).await;
        found.map_err(|error| {
            eprintln!("The files of a conversation cannot be searched: {error}");
            UNREADABLE.to_owned()
        })
    }
}

/// What the database has to know, so that a grant can point to it.
pub fn rows(known: &[About]) -> Vec<ToolRow> {
    let rows = known.iter().map(|tool| ToolRow {
        name: tool.name.clone(),
        description: tool.description.clone(),
        input: tool.input.clone(),
        dangerous: tool.dangerous,
    });
    rows.collect()
}

/// A saved agent brings its grants into every new conversation. A dangerous tool is different: the user
/// allows it each time anew, and is told about the risk (TOOL-03).
pub fn check_saved(grants: &Grants, known: &[About]) -> Result<(), Problem> {
    for tool in grants.keys() {
        let mut known = known.iter();
        match known.find(|about| about.name == *tool) {
            None => return Err(Problem::unknown_tool()),
            Some(about) if about.dangerous => {
                return Err(Problem::new(
                    Reason::DangerousTool,
                    "This tool can do harm, so it is allowed anew in each conversation.",
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

pub async fn list_tools(State(rooms): App) -> Json<Vec<ToolView>> {
    let can_search = can_search(&*rooms.store).await;
    let can_run = rooms.commands.look_if_needed().await;
    let own = own().into_iter().map(|tool| {
        let works = match tool.name.as_str() {
            WEB_SEARCH => can_search,
            BASH => can_run,
            _ => true,
        };
        let sends_out = [WEB_SEARCH, FETCH_PAGE].contains(&tool.name.as_str());
        tool_view(tool, ToolSource::Hobha, works, sends_out)
    });
    let added = rooms.added.tools().into_iter().map(|tool| {
        let from = match rooms.added.label(&tool) {
            Some(label) => ToolSource::Server { label },
            None => ToolSource::Service,
        };
        let works = rooms.added.is_ready(&tool.name);
        // Nobody knows what a server does with what it is told.
        tool_view(describe(&tool), from, works, true)
    });
    Json(own.chain(added).collect())
}

fn tool_view(tool: About, from: ToolSource, works: bool, sends_out: bool) -> ToolView {
    ToolView {
        name: tool.name,
        description: tool.description,
        from,
        dangerous: tool.dangerous,
        sends_out,
        usual: match tool.usual {
            Mode::Allow => GrantMode::Allow,
            Mode::Ask => GrantMode::Ask,
            Mode::Deny => GrantMode::Deny,
        },
        works,
    }
}

/// TOOL-02. It can also be changed while the conversation runs.
pub async fn grant(State(rooms): App, Id(id): Id, Body(new): Body<GrantRequest>) -> Done {
    let talk = rooms.talk(id).await?;
    talk.grant(new.agent, &new.tool, new.mode).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The number of a call is only unique in its conversation, so the address names both.
pub async fn approve(
    State(rooms): App,
    which: Result<Path<(Uuid, u64)>, axum::extract::rejection::PathRejection>,
    Body(answer): Body<ApprovalRequest>,
) -> Done {
    let Ok(Path((id, call))) = which else {
        return Err(Problem::invalid());
    };
    let talk = rooms.talk(SessionId(id)).await?;
    talk.approve(Seq(call), answer.allow).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::time::Duration;

    use super::*;

    #[test]
    fn tool_03_a_dangerous_tool_is_not_saved_with_an_agent() {
        let about = |name: &str, dangerous| About {
            name: name.into(),
            description: String::new(),
            input: json!({}),
            dangerous,
            usual: Mode::Deny,
            time_limit: Duration::ZERO,
        };
        let known = [about("bash", true), about("web_search", false)];
        let check = |tool: &str| {
            let grants = Grants::from([(tool.to_owned(), GrantMode::Allow)]);
            check_saved(&grants, &known).map_err(|problem| problem.reason)
        };
        assert_eq!(check("web_search"), Ok(()));
        assert_eq!(check("bash"), Err(Reason::DangerousTool));
        assert_eq!(check("nothing"), Err(Reason::UnknownTool));
    }
}
