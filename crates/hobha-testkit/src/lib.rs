//! Mock provider, fixtures and in-memory store for tests.

mod memory_store;
mod mock_provider;

pub use memory_store::MemoryStore;
pub use mock_provider::{MockProvider, MockReply};
