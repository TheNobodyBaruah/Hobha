//! Reads in the files that the user added (TOOL-01).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{About, Granted, Mode, Output, Passage, Tool, ToolError};

pub const READ_DOCUMENT: &str = "read_document";

/// How much of the names of the files the description repeats, in bytes.
const MOST_NAMES: usize = 500;

/// The files that can be read. The tool can reach nothing else.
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
    pub fn new(files: Vec<FileInfo>, shelf: Arc<dyn Shelf>) -> ReadDocument {
        ReadDocument {
            about: ReadDocument::about_files(&files),
            files,
            shelf,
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
            (_, 0) => format!(" The files are:{names}."),
            (_, left) => format!(
                " The files are:{names}; and {left} more. Without any input you get the whole list."
            ),
        };
        About {
            name: READ_DOCUMENT.into(),
            description: format!(
                "Reads in the files that the user gave everyone. Give a file and a page, or words to search for.{files}"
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

    /// The one file with this name. Part of a name is enough if it fits to only one.
    fn find(&self, name: &str) -> Option<usize> {
        let wanted = name.to_lowercase();
        let same = |file: &FileInfo| file.name.to_lowercase() == wanted;
        if let Some(place) = self.files.iter().position(same) {
            return Some(place);
        }
        let files = self.files.iter().enumerate();
        let mut similar = files.filter(|(_, file)| file.name.to_lowercase().contains(&wanted));
        match (similar.next(), similar.next()) {
            (Some((place, _)), None) => Some(place),
            _ => None,
        }
    }

    fn list(&self) -> String {
        let files: Vec<String> = self.files.iter().map(FileInfo::in_words).collect();
        format!("The files are: {}.", files.join("; "))
    }

    async fn read(&self, name: &str, page: u32) -> Result<Output, ToolError> {
        let Some(place) = self.find(name) else {
            let list = self.list();
            return Err(ToolError::Failed(format!("There is no such file. {list}")));
        };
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
                let found = self.shelf.search(&words).await;
                let found = found.map_err(ToolError::Failed)?;
                if found.is_empty() {
                    return Ok(Output::text("Nothing in the files fits to that.".into()));
                }
                Ok(shown(found))
            }
            (None, Some(file)) => self.read(&file, page_number(&input.page)?).await,
            (None, None) => Ok(Output::text(self.list())),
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

/// Small models also write `"3"` or `3.0`. Without a number it is the first page.
fn page_number(page: &Value) -> Result<u32, ToolError> {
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
