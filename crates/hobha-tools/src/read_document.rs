//! Reads in the files that the user added, and in those that agents wrote (TOOL-01).
//!
//! The two are kept apart. The user's files never change, and an answer can name their pages by a number. A
//! file from an agent can be another one a minute later, so it has no numbers. Its name does not go into the
//! description either, because that stands among Hobha's own words, and a model chose the name (SEC-03).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::spawn_blocking;

use crate::parts::{part, parts};
use crate::{About, Granted, Mode, Output, Passage, Tool, ToolError, Workspace};

pub const READ_DOCUMENT: &str = "read_document";

/// How much of the names of the files the description repeats, in bytes.
const MOST_NAMES: usize = 500;

/// How long the pieces of a written file are that a search shows, in bytes, and how many it shows.
const PIECE: usize = 1000;
const MOST_PIECES: usize = 3;

/// The user's files. Beside them and the workspace, the tool can reach nothing.
#[async_trait]
pub trait Shelf: Send + Sync {
    /// A page of a file, by its place in the list. A file without pages has only page 1. Empty if there is
    /// nothing on it. The error is for the model.
    async fn read(&self, file: usize, page: u32) -> Result<Vec<Passage>, String>;

    /// The pieces that fit best, the best first.
    async fn search(&self, words: &str) -> Result<Vec<Passage>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    pub name: String,
    /// `None` if it has no pages.
    pub pages: Option<u32>,
}

pub struct ReadDocument {
    about: About,
    files: Vec<FileInfo>,
    shelf: Arc<dyn Shelf>,
    workspace: Workspace,
}

/// Every field can be left out. Models also write `""` or `null` for that.
#[derive(Deserialize)]
struct Input {
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    page: Value,
    #[serde(default)]
    search: Option<String>,
}

impl ReadDocument {
    #[must_use]
    pub fn new(
        mut files: Vec<FileInfo>,
        shelf: Arc<dyn Shelf>,
        workspace: Workspace,
    ) -> ReadDocument {
        name_apart(&mut files);
        ReadDocument {
            about: ReadDocument::about_files(&files),
            files,
            shelf,
            workspace,
        }
    }

    /// What there is to say about the tool when these are the files.
    #[must_use]
    pub fn about_files(files: &[FileInfo]) -> About {
        let mut names = String::new();
        let mut left = files.len();
        for file in files {
            if names.len() + file.name.len() > MOST_NAMES {
                break;
            }
            names.push_str(if names.is_empty() { " " } else { "; " });
            names.push_str(&file.in_words());
            left -= 1;
        }
        let files = match (files.len(), left) {
            (0, _) => String::new(),
            (_, 0) => format!(" The user's files are:{names}."),
            (_, left) => format!(" The user's files are:{names}; and {left} more."),
        };
        About {
            name: READ_DOCUMENT.into(),
            description: format!(
                "Reads in the user's files, and in those written with write_file. Give a file and a page, or words to \
                 search for. Without any input you get the list.{files}"
            ),
            input: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "The name of the file" },
                    "page": { "type": "integer", "description": "Which page of that file to read" },
                    "search": { "type": "string", "description": "What to look for in all files, instead of reading a page" },
                },
            }),
            dangerous: false,
            usual: Mode::Allow,
            time_limit: Duration::from_secs(30),
        }
    }

    fn list(&self, written: &[String]) -> String {
        let mut list = Vec::new();
        if !self.files.is_empty() {
            let files: Vec<String> = self.files.iter().map(FileInfo::in_words).collect();
            list.push(format!("The user's files are: {}.", files.join("; ")));
        }
        if !written.is_empty() {
            let written: Vec<String> = written.iter().map(|name| format!("\"{name}\"")).collect();
            list.push(format!("Files written by agents: {}.", written.join("; ")));
        }
        if list.is_empty() {
            list.push("There are no files yet.".into());
        }
        list.join(" ")
    }

    /// A file of the user comes before one from an agent.
    async fn read(&self, name: &str, page: u32) -> Result<Output, ToolError> {
        let users: Vec<&str> = self.files.iter().map(|file| file.name.as_str()).collect();
        if let Some(place) = find(&users, name) {
            return self.read_users(place, page).await;
        }
        let written = self.written(Workspace::files).await?;
        if let Some(place) = find(&written, name) {
            return self.read_written(written[place].clone(), page).await;
        }
        let list = self.list(&written);
        Err(ToolError::Failed(format!("There is no such file. {list}")))
    }

    async fn read_users(&self, place: usize, page: u32) -> Result<Output, ToolError> {
        let file = &self.files[place];
        // Small models guess a page also for a file that has none.
        let page = if file.pages.is_some() { page } else { 1 };
        let found = self.shelf.read(place, page).await;
        let found = found.map_err(ToolError::Failed)?;
        if found.is_empty() {
            let file = file.in_words();
            return Err(ToolError::Failed(format!(
                "There is no text on page {page}. The file is {file}."
            )));
        }
        let mut output = shown(found);
        let about = match file.pages {
            Some(1) => "has 1 page.".into(),
            Some(pages) => format!("has {pages} pages."),
            None => "has no pages. This is its text:".into(),
        };
        output.text = format!("\"{}\" {about}\n\n{}", file.name, output.text);
        Ok(output)
    }

    async fn read_written(&self, name: String, page: u32) -> Result<Output, ToolError> {
        let wanted = name.clone();
        let text = self.written(move |files| files.read(&wanted)).await?;
        let text = text.map_err(ToolError::Failed)?;
        let what = format!("\"{name}\", written by an agent");
        part(&what, &text, page).map(Output::text)
    }

    /// Looks for the words in what agents wrote. The pieces with the most of them come first.
    async fn search_written(&self, words: &str) -> Result<Vec<String>, ToolError> {
        let words: Vec<String> = words
            .to_lowercase()
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| word.chars().count() > 2)
            .map(str::to_owned)
            .collect();
        self.written(move |files| {
            let mut found = Vec::new();
            for name in files.files() {
                let text = files.read(&name).unwrap_or_default();
                for piece in parts(&text, PIECE) {
                    let small = piece.to_lowercase();
                    let hits = words.iter().filter(|word| small.contains(*word)).count();
                    if hits > 0 {
                        let piece = piece.trim();
                        found.push((hits, format!("\"{name}\", written by an agent:\n{piece}")));
                    }
                }
            }
            found.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
            let best = found.into_iter().take(MOST_PIECES);
            best.map(|(_, piece)| piece).collect()
        })
        .await
    }

    /// Reading a folder may take a moment, and would hold up everything else here. So another thread does it.
    async fn written<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Workspace) -> T + Send + 'static,
    ) -> Result<T, ToolError> {
        let workspace = self.workspace.clone();
        let done = spawn_blocking(move || work(&workspace)).await;
        done.map_err(|crash| ToolError::Failed(crash.to_string()))
    }
}

#[async_trait]
impl Tool for ReadDocument {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let input: Input = granted.input(self)?;
        let filled = |text: Option<String>| {
            let text = text.unwrap_or_default().trim().to_owned();
            (!text.is_empty()).then_some(text)
        };
        match (filled(input.search), filled(input.file)) {
            (Some(words), _) => {
                let mut found = Vec::new();
                if !self.files.is_empty() {
                    let users = self.shelf.search(&words).await;
                    found = users.map_err(ToolError::Failed)?;
                }
                let mut output = shown(found);
                for piece in self.search_written(&words).await? {
                    if !output.text.is_empty() {
                        output.text.push_str("\n\n");
                    }
                    output.text.push_str(&piece);
                }
                if output.text.is_empty() {
                    output.text = "Nothing in the files fits to that.".into();
                }
                Ok(output)
            }
            (None, Some(file)) => self.read(&file, page_number(&input.page)?).await,
            (None, None) => {
                let written = self.written(Workspace::files).await?;
                Ok(Output::text(self.list(&written)))
            }
        }
    }
}

impl FileInfo {
    fn in_words(&self) -> String {
        match self.pages {
            Some(1) => format!("\"{}\", 1 page", self.name),
            Some(pages) => format!("\"{}\", {pages} pages", self.name),
            None => format!("\"{}\", no pages", self.name),
        }
    }
}

/// Two links or files can have the same name. The second one then ends with "(2)", so that both can be opened.
fn name_apart(files: &mut [FileInfo]) {
    for place in 1..files.len() {
        let (before, rest) = files.split_at_mut(place);
        let there = |name: &str| before.iter().any(|file| file.name == name);
        let name = rest[0].name.clone();
        let mut number = 1;
        while there(&rest[0].name) {
            number += 1;
            rest[0].name = format!("{name} ({number})");
        }
    }
}

/// The one file with this name. Part of a name is enough if it fits to only one.
fn find(files: &[impl AsRef<str>], name: &str) -> Option<usize> {
    let wanted = name.to_lowercase();
    let files = files.iter().map(|file| file.as_ref().to_lowercase());
    if let Some(place) = files.clone().position(|file| file == wanted) {
        return Some(place);
    }
    let mut similar = files.enumerate().filter(|(_, file)| file.contains(&wanted));
    match (similar.next(), similar.next()) {
        (Some((place, _)), None) => Some(place),
        _ => None,
    }
}

/// Small models also write `"3"` or `3.0`. Without a number it is the first page.
pub(crate) fn page_number(page: &Value) -> Result<u32, ToolError> {
    let number = match page {
        Value::Null => Some(1.0),
        Value::String(text) if text.trim().is_empty() => Some(1.0),
        Value::String(text) => text.trim().parse().ok(),
        other => other.as_f64(),
    };
    match number {
        Some(number) if number >= 1.0 && number.fract() == 0.0 && number <= f64::from(u32::MAX) => {
            Ok(number as u32)
        }
        _ => Err(ToolError::BadInput(
            "page must be a whole number from 1".into(),
        )),
    }
}

fn shown(places: Vec<Passage>) -> Output {
    let texts: Vec<String> = places.iter().map(Passage::shown).collect();
    Output {
        text: texts.join("\n\n"),
        places,
    }
}

impl Passage {
    fn shown(&self) -> String {
        let Passage {
            number,
            name,
            page,
            text,
        } = self;
        let page = page.map_or_else(String::new, |page| format!(", page {page}"));
        format!("[{number}] \"{name}\"{page}:\n{text}")
    }
}
