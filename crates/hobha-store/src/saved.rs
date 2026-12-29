//! What the user saves to use again: providers and agents.

use async_trait::async_trait;
use hobha_domain::{Avatar, Grants, Thinking, Voice};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::StoreError;

/// Where saved providers and agents are kept. Changing or deleting one that is not there gives
/// [`StoreError::NotFound`].
#[async_trait]
pub trait SavedItems: Send + Sync {
    /// Oldest first.
    async fn providers(&self) -> Result<Vec<SavedProvider>, StoreError>;
    async fn add_provider(&self, provider: &SavedProvider) -> Result<(), StoreError>;
    async fn change_provider(&self, provider: &SavedProvider) -> Result<(), StoreError>;
    /// Agents that used it are kept, without a provider.
    async fn delete_provider(&self, id: Uuid) -> Result<(), StoreError>;

    /// In alphabetical order.
    async fn agents(&self) -> Result<Vec<SavedAgent>, StoreError>;
    async fn add_agent(&self, agent: &SavedAgent) -> Result<(), StoreError>;
    async fn change_agent(&self, agent: &SavedAgent) -> Result<(), StoreError>;
    async fn delete_agent(&self, id: Uuid) -> Result<(), StoreError>;
}

/// A service that runs models. Its key is only in the keychain (SEC-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProvider {
    pub id: Uuid,
    pub kind: ProviderKind,
    pub label: String,
    /// `None` if Hobha knows the address of this kind.
    pub address: Option<String>,
    /// The name of the keychain entry with its key. `None` if it has no key.
    pub key_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Openai,
    Anthropic,
    Gemini,
    Nvidia,
    Deepseek,
    Minimax,
    Openrouter,
    /// Models on this computer.
    Ollama,
    /// Any other address that offers OpenAI's "Chat Completions" format.
    OpenaiCompatible,
}

/// An agent to use in new conversations. Each conversation takes a copy (AGT-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SavedAgent {
    pub id: Uuid,
    pub name: String,
    pub avatar: Avatar,
    pub system_prompt: String,
    pub provider: Option<Uuid>,
    pub model: String,
    pub thinking: Thinking,
    /// How many tokens it reads in one turn (CTX-04). `None` for the usual number.
    #[serde(default)]
    pub reads_at_most: Option<u32>,
    /// `None` for the usual voice of its creature.
    #[serde(default)]
    pub voice: Option<Voice>,
    /// What it may do with tools. One that is not in here has the mode that new agents begin with.
    #[serde(default)]
    pub grants: Grants,
}
