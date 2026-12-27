//! MCP client that turns MCP tools into Hobha tools.
//!
//! An MCP server is a program, on this computer or elsewhere, that offers tools: <https://modelcontextprotocol.io>.
//! Whatever it says about itself or its tools could be meant to mislead. So the user approves each tool, and only
//! the words that were approved ever reach a model (TOOL-07).
//!
//! This crate knows nothing about Hobha's conversations, so that other projects can use it.

mod connect;
mod connection;
mod server;
mod tool;

pub use connect::McpError;
pub use connection::{BadConnection, Connection, Program, is_private_enough};
pub use server::{Server, Source};
pub use tool::{McpTool, Offered};
