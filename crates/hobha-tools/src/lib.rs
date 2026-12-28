//! The tool trait, registry, grants and built-in tools.
//!
//! This crate knows nothing about Hobha's conversations, so that other projects can use it.

mod fetch_page;
mod grants;
mod http_tool;
mod parts;
mod read_document;
mod searxng;
mod tavily;
mod toolbox;
mod web;
mod web_search;
mod workspace;
mod write_file;

pub use fetch_page::{FETCH_PAGE, FetchPage, ToText};
pub use grants::{Answer, GrantPolicy, Granted, Mode, Question};
pub use http_tool::{BadHttpTool, HttpService, HttpTool, Key, Method, Parameter, Shape};
pub use parts::without_numbers;
pub use read_document::{FileInfo, READ_DOCUMENT, ReadDocument, Shelf};
pub use searxng::SearXng;
pub use tavily::Tavily;
pub use toolbox::{About, Output, Passage, Tool, ToolError, Toolbox};
pub use web::{Ask, Download, GetPage, Kind, Reply, Web, WebError};
pub use web_search::{Hit, SearchTheWeb, WEB_SEARCH, WebSearch};
pub use workspace::{MOST_FILES, MOST_LETTERS, Workspace};
pub use write_file::{UsersFiles, WRITE_FILE, WriteFile};
