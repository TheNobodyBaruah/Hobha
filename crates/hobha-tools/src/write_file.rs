//! Writes text files into one folder (TOOL-05).

use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use tokio::task::spawn_blocking;

use crate::{About, Granted, Mode, Output, Tool, ToolError, Workspace};

pub const WRITE_FILE: &str = "write_file";

pub struct WriteFile {
    about: About,
    workspace: Workspace,
    users: UsersFiles,
}

/// The names of the user's own files, which are kept somewhere else. No other file gets such a name, because a
/// reader could not tell the two apart.
#[derive(Debug, Clone)]
pub struct UsersFiles {
    in_small_letters: Vec<String>,
}

impl UsersFiles {
    #[must_use]
    pub fn new(names: &[String]) -> UsersFiles {
        UsersFiles {
            in_small_letters: names.iter().map(|name| name.to_lowercase()).collect(),
        }
    }

    pub fn check(&self, name: &str) -> Result<(), String> {
        if self.in_small_letters.contains(&name.to_lowercase()) {
            return Err("One of the user's own files has this name. Use another one.".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Input {
    file: String,
    text: String,
}

impl WriteFile {
    #[must_use]
    pub fn new(workspace: Workspace, users: UsersFiles) -> WriteFile {
        WriteFile {
            about: WriteFile::describe(),
            workspace,
            users,
        }
    }

    #[must_use]
    pub fn describe() -> About {
        About {
            name: WRITE_FILE.into(),
            description:
                "Saves a text file for the user and everyone here. A file with the same name is replaced."
                    .into(),
            input: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "A simple name without folders, such as plan.md" },
                    "text": { "type": "string", "description": "Everything that the file should have" },
                },
                "required": ["file", "text"],
            }),
            dangerous: true,
            usual: Mode::Deny,
            time_limit: Duration::from_secs(30),
        }
    }
}

#[async_trait]
impl Tool for WriteFile {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Input { file, text } = granted.input(self)?;
        let name = file.trim();
        let name = name.strip_prefix("./").unwrap_or(name).to_owned();
        self.users.check(&name).map_err(ToolError::Failed)?;
        let text = text.replace('\0', "");
        let workspace = self.workspace.clone();
        let said = format!("Saved as \"{name}\".");
        let replaced = spawn_blocking(move || workspace.write(&name, &text)).await;
        let replaced = replaced.map_err(|crash| ToolError::Failed(crash.to_string()))?;
        Ok(Output::text(match replaced.map_err(ToolError::Failed)? {
            true => format!("{said} It replaced the file that was there."),
            false => said,
        }))
    }
}
