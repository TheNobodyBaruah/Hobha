//! The tool trait, registry, grants and built-in tools.
//!
//! This crate knows nothing about Hobha's conversations, so that other projects can use it.

mod grants;
mod read_document;
mod toolbox;

pub use grants::{Answer, GrantPolicy, Granted, Mode, Question};
pub use read_document::{FileInfo, READ_DOCUMENT, ReadDocument, Shelf};
pub use toolbox::{About, Output, Passage, Tool, ToolError, Toolbox};
