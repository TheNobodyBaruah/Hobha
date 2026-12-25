//! The chat provider trait and the adapters for each model provider.
//!
//! This crate knows nothing about Hobha's conversations, so that other projects can use it.

mod key;
mod openai_compatible;
mod sse;

use std::time::Duration;

use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};

pub use key::ApiKey;
pub use openai_compatible::{OpenAiCompatible, base_address};

/// A service that runs chat models.
pub trait ChatProvider: Send + Sync {
    /// Asks the model for a reply, which arrives piece by piece. Nothing is sent until the stream is
    /// read, and dropping the stream cancels the request.
    fn stream(&self, request: ChatRequest) -> ReplyStream;
}

pub type ReplyStream = BoxStream<'static, Result<StreamItem, ProviderError>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    /// How hard to think, in the provider's own words, such as `none` or `high`. `None` sends no
    /// setting at all, which is the only safe choice for a model we know nothing about (THK-07).
    pub reasoning_effort: Option<String>,
    /// The longest reply allowed. Many providers count the thinking as part of it.
    pub max_output_tokens: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    #[serde(rename = "content")]
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    /// Instructions for the model.
    System,
    /// What others said to it.
    User,
    /// What it said itself.
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamItem {
    TextDelta(String),
    /// Part of the model's thinking. Never add this to a reply's text (THK-03).
    ThoughtDelta(String),
    Usage(Usage),
    /// Always the last item of a complete reply.
    Done(StopReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    /// Includes thinking.
    pub output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    Finished,
    /// It reached the longest reply allowed.
    TooLong,
    /// The provider held back the rest.
    Filtered,
    Other(String),
}

/// These messages may be shown and logged, so they never contain a key (SEC-01).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("the address is not valid")]
    BadAddress,
    #[error("refusing to send a key over a connection that is not encrypted")]
    NotEncrypted,
    #[error("the provider did not accept the key, or the key may not use this model")]
    KeyRefused,
    #[error("the provider's rate limit was reached")]
    RateLimited { retry_after: Option<Duration> },
    #[error("the provider does not know this model, or its address is wrong (404): {0}")]
    NotFound(String),
    #[error("the provider refused the request ({status}): {message}")]
    Refused { status: u16, message: String },
    #[error("the provider cannot be reached: {0}")]
    Unavailable(String),
    #[error("the provider is too busy or has a problem ({0})")]
    Busy(String),
    #[error(
        "the model sent nothing for {0:?}. It may be overloaded: try later, or use another model"
    )]
    Silent(Duration),
    #[error("the reply broke off: {0}")]
    Broken(String),
}

impl ProviderError {
    /// Could the same request work a little later (RUN-10)?
    #[must_use]
    pub fn worth_retrying(&self) -> bool {
        match self {
            ProviderError::RateLimited { .. }
            | ProviderError::Unavailable(_)
            | ProviderError::Busy(_)
            | ProviderError::Silent(_)
            | ProviderError::Broken(_) => true,
            ProviderError::BadAddress
            | ProviderError::NotEncrypted
            | ProviderError::KeyRefused
            | ProviderError::NotFound(_)
            | ProviderError::Refused { .. } => false,
        }
    }
}
