//! Mock provider, fixtures and in-memory store for tests.

mod database;
mod memory_store;
mod mock_provider;
mod notebook;
mod pretend_mcp;
mod pretend_model;
mod pretend_recorder;
mod pretend_sandbox;
mod pretend_voices;
mod test_clock;

pub use database::with_database;
pub use memory_store::MemoryStore;
pub use mock_provider::{MockProvider, MockReply};
pub use notebook::Notebook;
pub use pretend_mcp::{PretendMcp, be_an_mcp_server, mcp_tool};
pub use pretend_model::PretendModel;
pub use pretend_recorder::PretendRecorder;
pub use pretend_sandbox::PretendSandbox;
pub use pretend_voices::{PretendCloud, PretendVoices};
pub use test_clock::TestClock;
