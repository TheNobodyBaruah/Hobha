//! Builds each agent's prompt, with budgets, summaries and retrieval.

mod aftertalk;
mod budget;
mod prompt;
mod search;
mod sources;
mod story;
mod summary;
mod thread;

pub use budget::{
    Budget, LEAST_LIMIT, USUAL_LIMIT, asking_size, may_ask, reading_limit, result_size,
    room_for_result, shorten_result, size, tokens, tool_size,
};
pub use prompt::{Files, Offer, Place, Prompt, build_prompt, fits_whole, has_room, system_prompt};
pub use search::{Embedder, ModelProblem, SearchModel, merge};
pub use sources::{named_sources, search_question};
pub use story::{Before, Story};
pub use summary::{SummaryTask, next_summary};
