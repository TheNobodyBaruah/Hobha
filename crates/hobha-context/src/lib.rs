//! Builds each agent's prompt, with budgets, summaries and retrieval.

mod budget;
mod prompt;
mod search;
mod sources;
mod summary;
mod thread;

pub use budget::{Budget, LEAST_LIMIT, USUAL_LIMIT, reading_limit, size, tokens};
pub use prompt::{Files, Place, Prompt, build_prompt, fits_whole, has_room, system_prompt};
pub use search::{Embedder, ModelProblem, SearchModel, merge};
pub use sources::{named_sources, search_question};
pub use summary::{SummaryTask, next_summary};
