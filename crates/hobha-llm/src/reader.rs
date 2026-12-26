//! What the four formats have in common when a reply arrives.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{ChatMessage, ProviderError, Service, StopReason, StreamItem, Usage};

/// Understands the events of one format. It remembers what it needs until the reply is complete.
pub(crate) trait Reader: Send {
    /// What one event adds to the reply. Whatever is about its end goes into `end`.
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError>;

    /// The complete reply as it was received, if the service needs it back like that (THK-04).
    fn reply_to_keep(&mut self) -> Option<Value>;
}

/// How a reply ended.
#[derive(Debug, Default)]
pub(crate) struct End {
    /// Some services count again and again. Only their last count is right.
    pub usage: Option<Usage>,
    /// Without a reason for stopping, half a sentence would look like a finished one.
    pub stopped: Option<StopReason>,
    /// Nothing more will come.
    pub complete: bool,
}

pub(crate) fn parse<T: DeserializeOwned>(event: &str) -> Result<T, ProviderError> {
    serde_json::from_str(event).map_err(|error| ProviderError::Broken(error.to_string()))
}

/// Turns an error in the middle of a reply into one of ours. `kind` is the service's own word for it.
pub(crate) fn problem(kind: &str, message: Option<&str>) -> ProviderError {
    let message = message.unwrap_or("no reason given").to_owned();
    match kind {
        "rate_limit_error" | "rate_limit_exceeded" | "slow_down" | "RESOURCE_EXHAUSTED" => {
            ProviderError::RateLimited { retry_after: None }
        }
        "overloaded_error"
        | "api_error"
        | "server_error"
        | "server_is_overloaded"
        | "UNAVAILABLE"
        | "INTERNAL" => ProviderError::Busy(message),
        _ => ProviderError::Broken(message),
    }
}

/// Takes a part out of an event, for example `/candidates/0`. A part that is not there is `Null`. Writing
/// `event["candidates"][0]` instead would stop the program in that case.
pub(crate) fn take(event: &mut Value, path: &str) -> Value {
    event.pointer_mut(path).map(Value::take).unwrap_or_default()
}

/// Marks a reply with where it came from, because no other model can use it.
pub(crate) fn keep(service: Service, model: &str, reply: Value) -> Value {
    json!({ "service": service, "model": model, "reply": reply })
}

/// The reply that was kept with this message, if it came from the same model.
pub(crate) fn kept<'a>(
    message: &'a ChatMessage,
    service: Service,
    model: &str,
) -> Option<&'a Value> {
    let data = message.reasoning.as_ref()?;
    let same = data["service"] == json!(service) && data["model"] == model;
    same.then(|| data.get("reply")).flatten()
}
