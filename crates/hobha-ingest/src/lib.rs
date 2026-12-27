//! Turns PDF, DOCX, HTML, Markdown and text files into plain text, and the text into pieces.
//!
//! Files come from anywhere, and a broken one can stop a program or keep it busy forever. So the app reads
//! them in a separate process, with [`Reader`]. If that one fails, Hobha goes on.

mod docx;
mod html;
mod pdf;
mod pieces;
mod process;
mod text;

use serde::{Deserialize, Serialize};

pub use pieces::{MOST_IN_PIECE, OVERLAP, Piece, split};
pub use process::{READ_DOCUMENT, ReadFile, Reader, answer};
pub use text::same_signs;

/// The largest file, in bytes (the owner's decision).
pub const MOST_FILE: usize = 50 * 1024 * 1024;
/// The most text from one file, in bytes. A book has about one million.
pub const MOST_TEXT: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Pdf,
    Docx,
    Html,
    Markdown,
    Text,
    /// HTML from a website, with menus around its main part. A file of the user is always read whole.
    WebPage,
}

impl Format {
    /// What a file with this name is.
    pub fn of(name: &str) -> Result<Format, Unreadable> {
        let (_, end) = name.rsplit_once('.').ok_or(Unreadable::UnknownFormat)?;
        match end.to_ascii_lowercase().as_str() {
            "pdf" => Ok(Format::Pdf),
            "docx" => Ok(Format::Docx),
            "html" | "htm" => Ok(Format::Html),
            "md" | "markdown" => Ok(Format::Markdown),
            "txt" | "text" => Ok(Format::Text),
            _ => Err(Unreadable::UnknownFormat),
        }
    }
}

/// One page of a PDF, or the whole text of any other file, which has no pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub number: Option<u32>,
    pub text: String,
}

/// Why a file could not be read, in words for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum Unreadable {
    #[error("Hobha can read PDF, DOCX, HTML, Markdown and text files.")]
    UnknownFormat,
    #[error("This file is larger than 50 MB.")]
    TooLarge,
    #[error("This file has too much text for one document.")]
    TooMuchText,
    #[error("This file is protected with a password.")]
    Protected,
    #[error("This file has no text. If it was scanned, it holds only pictures of the pages.")]
    NoText,
    #[error("This is not a text file.")]
    NotText,
    #[error("This file is damaged, or it is not what its name says.")]
    Damaged,
    #[error("Reading this file took too long.")]
    TookTooLong,
}

/// Reads a file in this process. Outside of tests, use [`Reader`]. Pages without any text are left out.
pub fn read(format: Format, bytes: &[u8]) -> Result<Vec<Page>, Unreadable> {
    if bytes.len() > MOST_FILE {
        return Err(Unreadable::TooLarge);
    }
    let pages = match format {
        Format::Pdf => pdf::read(bytes)?,
        Format::Docx => vec![whole(docx::read(bytes)?)],
        Format::Html => vec![whole(html::read(&text::decode(bytes, true)?))],
        Format::WebPage => vec![whole(html::read_main(&text::decode(bytes, true)?))],
        Format::Markdown | Format::Text => vec![whole(text::decode(bytes, false)?)],
    };
    let mut length = 0;
    let mut clean = Vec::new();
    for page in pages {
        let text = text::clean(&page.text);
        length += text.len();
        if length > MOST_TEXT {
            return Err(Unreadable::TooMuchText);
        }
        if !text.is_empty() {
            clean.push(Page { text, ..page });
        }
    }
    if clean.is_empty() {
        return Err(Unreadable::NoText);
    }
    Ok(clean)
}

fn whole(text: String) -> Page {
    Page { number: None, text }
}
