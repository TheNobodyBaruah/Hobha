//! The tools that agents can be allowed to use, and the user's answers (PRD section 7.5).
//!
//! No address runs a tool. Only the actor does that, for a model that asked and has the permission.

use std::sync::Arc;

use async_trait::async_trait;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hobha_domain::{GrantMode, Grants, Seq, SessionId};
use hobha_orchestrator::Tools;
use hobha_store::ToolRow;
use hobha_tools::{About, Mode, Passage, ReadDocument, Shelf, Toolbox};
use uuid::Uuid;

use crate::api::{App, Body, Done, Id};
use crate::documents::Library;
use crate::problem::{Problem, Reason};
use crate::wire::{ApprovalRequest, GrantRequest, ToolView};

/// Everything an agent may get, whatever the conversation is about.
pub struct BuiltIn {
    pub library: Arc<Library>,
}

#[async_trait]
impl Tools for BuiltIn {
    fn known(&self) -> Vec<About> {
        vec![ReadDocument::about_files(&[])]
    }

    async fn toolbox(&self, documents: &[Uuid]) -> Toolbox {
        if documents.is_empty() {
            return Toolbox::default();
        }
        let files = match self.library.files(documents).await {
            Ok(files) => files,
            Err(error) => {
                eprintln!("The files of a conversation cannot be read: {error}");
                return Toolbox::default();
            }
        };
        let shelf = OpenFiles {
            library: self.library.clone(),
            documents: documents.to_vec(),
        };
        Toolbox::new(vec![Arc::new(ReadDocument::new(files, Arc::new(shelf)))])
    }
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
    let known = rooms.tools.known().into_iter().map(|tool| ToolView {
        name: tool.name,
        dangerous: tool.dangerous,
        usual: match tool.usual {
            Mode::Allow => GrantMode::Allow,
            Mode::Ask => GrantMode::Ask,
            Mode::Deny => GrantMode::Deny,
        },
    });
    Json(known.collect())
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
