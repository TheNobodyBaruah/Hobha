//! Builds each agent's prompt, with budgets, summaries and retrieval.

mod prompt;

pub use prompt::{build_prompt, system_prompt};
