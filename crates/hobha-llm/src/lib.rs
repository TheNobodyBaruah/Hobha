//! The chat provider trait and the adapters for each model provider.
//!
//! This crate knows nothing about Hobha's conversations, so that other projects can use it.

mod chat_completions;
mod generate_content;
mod key;
mod messages;
mod prices;
mod provider;
mod reader;
mod responses;
mod service;
mod sse;
mod thinking;

use std::time::Duration;

use futures::stream::BoxStream;
use serde_json::Value;

pub use key::ApiKey;
pub use provider::{Provider, base_address};
pub use service::Service;
pub use thinking::{ModelAbilities, Thinking, ThinkingSupport};

/// A service that runs chat models.
pub trait ChatProvider: Send + Sync {
    /// Asks the model for a reply, which arrives piece by piece. Nothing is sent until the stream is
    /// read, and dropping the stream cancels the request.
    fn stream(&self, request: ChatRequest) -> ReplyStream;

    /// Will the cost of this model's replies be known (RUN-09)?
    fn price_is_known(&self, model: &str) -> bool;
}

pub type ReplyStream = BoxStream<'static, Result<StreamItem, ProviderError>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    /// How much to think. A model that cannot do this is not told about it, so any choice is safe (THK-06).
    pub thinking: Thinking,
    /// The longest reply allowed. Many providers count the thinking as part of it.
    pub max_output_tokens: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
    /// What came with this message as `StreamItem::ReasoningData`, unchanged. It is then sent in place of
    /// `text`, but only to the model that it came from (THK-04).
    pub reasoning: Option<Value>,
}

impl ChatMessage {
    #[must_use]
    pub fn new(role: ChatRole, text: impl Into<String>) -> ChatMessage {
        ChatMessage {
            role,
            text: text.into(),
            reasoning: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Part of a summary of its thinking, which is all that some providers show (THK-01). Never add
    /// this to a reply's text either.
    SummaryDelta(String),
    /// Comes with every whole reply, also if the service did not count. Then its cost is `None`.
    Usage(Usage),
    /// Comes before `Done` if the provider needs this reply back as it was. Save it, show it to nobody,
    /// and send it back unchanged in `ChatMessage::reasoning` (THK-04).
    ReasoningData(Value),
    /// Always the last item of a complete reply.
    Done(StopReason),
}

/// What one reply used. Services count in different ways, but here each number means the same for all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Everything the model read, with the two parts below.
    pub input_tokens: u64,
    /// The service still had this from an earlier request, so it costs much less.
    pub cached_input_tokens: u64,
    /// The service keeps this for the next request. With some models that costs extra.
    pub stored_input_tokens: u64,
    /// Includes thinking.
    pub output_tokens: u64,
    /// In millionths of a US dollar. `None` when the price is not known.
    pub cost_micros: Option<u64>,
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
    /// Waiting does not help. The text is the provider's own.
    #[error("the account has no credit left, or has reached a spending limit: {0}")]
    NoCredit(String),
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
            | ProviderError::NoCredit(_)
            | ProviderError::NotFound(_)
            | ProviderError::Refused { .. } => false,
        }
    }
}
