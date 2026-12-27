//! Builds each agent's prompt, with budgets, summaries and retrieval.

mod prompt;
mod search;

pub use prompt::{build_prompt, system_prompt};
pub use search::{Embedder, ModelProblem, SearchModel, merge};
