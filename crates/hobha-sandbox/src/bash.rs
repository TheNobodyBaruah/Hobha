//! The tool `bash` (TOOL-06).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hobha_tools::{
    About, Granted, MOST_LETTERS, Mode, Output, Tool, ToolError, UsersFiles, Workspace,
};
use serde::Deserialize;
use serde_json::json;
use tokio::task::spawn_blocking;

use crate::container::COMMAND;
use crate::{File, Files, Ran, Sandbox};

pub const BASH: &str = "bash";

/// Longer ones do not fit into one argument inside of the container, in bytes.
const LONGEST: usize = 100_000;
/// So many files are named that could not be saved.
const NAMED: usize = 5;

pub struct Bash {
    about: About,
    sandbox: Arc<dyn Sandbox>,
    workspace: Workspace,
    users: UsersFiles,
}

#[derive(Deserialize)]
struct Input {
    command: String,
}

impl Bash {
    #[must_use]
    pub fn new(sandbox: Arc<dyn Sandbox>, workspace: Workspace, users: UsersFiles) -> Bash {
        Bash {
            about: Bash::describe(),
            sandbox,
            workspace,
            users,
        }
    }

    #[must_use]
    pub fn describe() -> About {
        About {
            name: BASH.into(),
            description: "Runs a bash command, also with python3 (only its standard library). There is no internet. \
                          It starts in a copy of the folder of write_file. Text files that it changes or makes there \
                          are saved, and nothing else. It has at most 60 seconds."
                .into(),
            input: json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "One command, or a whole script" },
                },
                "required": ["command"],
            }),
            dangerous: true,
            usual: Mode::Deny,
            // Longer than the command itself may take, so that its output is not lost when it is stopped.
            time_limit: COMMAND + Duration::from_secs(60),
        }
    }
}

#[async_trait]
impl Tool for Bash {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Input { command } = granted.input(self)?;
        if command.len() > LONGEST {
            let error = format!("The command is too long. It can have at most {LONGEST} letters.");
            return Err(ToolError::Failed(error));
        }
        let crashed = |crash: tokio::task::JoinError| ToolError::Failed(crash.to_string());
        let workspace = self.workspace.clone();
        let there = spawn_blocking(move || texts(&workspace)).await;
        let there = there.map_err(crashed)?;

        let ran = self.sandbox.run(&command, &there).await;
        let Ran {
            output,
            code,
            files,
        } = ran.map_err(ToolError::Failed)?;

        let mut said = match output.trim_end() {
            "" => "It wrote nothing.".to_owned(),
            output => output.to_owned(),
        };
        match code {
            Some(0) => {}
            Some(code) => said.push_str(&format!("\n\nIt ended with the error code {code}.")),
            None => {
                let seconds = COMMAND.as_secs();
                said.push_str(&format!(
                    "\n\nIt was stopped after {seconds} seconds. No files were saved."
                ));
                return Ok(Output::text(said));
            }
        }
        let (workspace, users) = (self.workspace.clone(), self.users.clone());
        let saved = spawn_blocking(move || save(&workspace, &users, &there, files)).await;
        said.push_str(&saved.map_err(crashed)?);
        Ok(Output::text(said))
    }
}

/// The files that the command gets.
fn texts(workspace: &Workspace) -> Vec<File> {
    let read = |name: String| {
        let content = workspace.read(&name).ok()?.into_bytes();
        Some(File { name, content })
    };
    workspace.files().into_iter().filter_map(read).collect()
}

/// Saves what is new, by the same rules as `write_file`, and says so.
fn save(workspace: &Workspace, users: &UsersFiles, before: &[File], files: Files) -> String {
    let (files, left_out) = match files {
        Files::There { files, left_out } => (files, left_out),
        Files::Unknown => return "\n\nIts files could not be read, so none were saved.".into(),
        Files::TooMuch => {
            return "\n\nThere are too many files, or they are too large. None were saved.".into();
        }
    };
    let before: HashMap<&str, &[u8]> = before
        .iter()
        .map(|file| (file.name.as_str(), file.content.as_slice()))
        .collect();
    let mut saved = Vec::new();
    let mut refused = Vec::new();
    for File { name, content } in files {
        if before.get(name.as_str()) == Some(&content.as_slice()) {
            continue;
        }
        let done = users.check(&name).and_then(|()| {
            // First, because only the start of such a file is here.
            if content.len() > MOST_LETTERS {
                return Err(format!(
                    "It is too long. The most is {MOST_LETTERS} letters."
                ));
            }
            // Text has no zeros in it, but nearly everything else has.
            let text = String::from_utf8(content).ok();
            let text = text.filter(|text| !text.contains('\0'));
            workspace.write(&name, &text.ok_or("This is not text.")?)
        });
        match done {
            Ok(_) => saved.push(format!("\"{name}\"")),
            Err(why) => refused.push(format!("{name:?}: {why}")),
        }
    }
    let other = |name: String| format!("{name:?}: Only files are saved, no folders and links.");
    refused.extend(left_out.into_iter().map(other));

    let mut said = String::new();
    if !saved.is_empty() {
        said.push_str(&format!("\n\nSaved: {}.", saved.join(", ")));
    }
    if !refused.is_empty() {
        let named = refused.iter().take(NAMED);
        let named: Vec<&str> = named.map(String::as_str).collect();
        said.push_str(&format!("\n\nNot saved:\n{}", named.join("\n")));
        if refused.len() > NAMED {
            said.push_str(&format!("\nand {} more", refused.len() - NAMED));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of a file would look like the whole one.
    #[test]
    fn tool_06_a_file_is_saved_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("hobha-save-{}", std::process::id()));
        let workspace = Workspace::new(folder.clone());
        // The archive gives at most one byte more than is allowed.
        let cut = |text: &str| text.as_bytes()[..=MOST_LETTERS].to_vec();
        let files = [
            ("zeros.txt", cut(&"a\0".repeat(MOST_LETTERS))),
            ("bengali.txt", cut(&"চাহ ".repeat(MOST_LETTERS))),
            ("short.txt", b"a\0b".to_vec()),
            ("fine.txt", b"Tea".to_vec()),
        ];
        let files = files.map(|(name, content)| File {
            name: name.into(),
            content,
        });
        let files = Files::There {
            files: files.into(),
            left_out: Vec::new(),
        };
        let said = save(&workspace, &UsersFiles::new(&[]), &[], files);
        let saved = workspace.files();
        let _ = std::fs::remove_dir_all(folder);
        assert_eq!(saved, ["fine.txt"], "{said}");
        assert_eq!(said.matches("too long").count(), 2, "{said}");
        assert_eq!(said.matches("not text").count(), 1, "{said}");
    }
}
