//! What the four formats have in common when a reply arrives.

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::thinking::Plan;
use crate::{
    ChatMessage, ChatRequest, ProviderError, Service, StopReason, StreamItem, ToolCall, Usage,
};

/// Understands the events of one format. It remembers what it needs until the reply is complete.
pub(crate) trait Reader: Send {
    /// What one event adds to the reply. Whatever is about its end goes into `end`.
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError>;

    /// The tools that the reply asks for. It is called once, when the reply is complete.
    fn calls(&mut self) -> Vec<ToolCall>;

    /// The complete reply as it was received, if the service needs it back like that (THK-04). With the calls.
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
pub(crate) fn problem(kind: &str, error: &Value) -> ProviderError {
    let message = error["message"].as_str();
    let message = message.unwrap_or("no reason given").to_owned();
    if no_credit(error) {
        return ProviderError::NoCredit(message);
    }
    if is_too_long(&error.to_string()) {
        return ProviderError::TooLong(message);
    }
    match kind {
        "rate_limit_error" | "rate_limit_exceeded" | "slow_down" | "RESOURCE_EXHAUSTED" => {
            ProviderError::RateLimited {
                retry_after: asked_wait(error),
            }
        }
        _ if error["code"] == 429 => ProviderError::RateLimited { retry_after: None },
        "overloaded_error"
        | "api_error"
        | "server_error"
        | "server_is_overloaded"
        | "UNAVAILABLE"
        | "INTERNAL" => ProviderError::Busy(message),
        _ => ProviderError::Broken(message),
    }
}

/// Is it about money? Services often answer that like a rate limit, but waiting does not help (RUN-10).
pub(crate) fn no_credit(error: &Value) -> bool {
    let words = [
        &error["type"],
        &error["code"],
        &error["details"]["error_code"],
    ];
    let mut words = words.into_iter().filter_map(Value::as_str);
    let is_about_money = |word: &str| {
        let known = [
            "insufficient_quota",
            "credit_balance_exhausted",
            "organization_usage_limit_exceeded",
            "billing_error",
            "enforced_spend_limit_reached",
        ];
        known.contains(&word) || word.ends_with("_spend_limit_exceeded")
    };
    error["code"] == 402 || words.any(is_about_money)
}

/// Does an error say that the model was given too much to read? Every service has its own words for it.
pub(crate) fn is_too_long(error: &str) -> bool {
    let error = error.to_lowercase();
    let words = [
        "context_length_exceeded",       // OpenAI
        "prompt is too long",            // Anthropic
        "input token count",             // Google
        "maximum context length",        // DeepSeek, NVIDIA, OpenRouter and most others
        "exceeds the context window",    // OpenAI in words
        "exceeds the available context", // llama.cpp
        "context window exceeds limit",  // MiniMax
    ];
    words.iter().any(|words| error.contains(words))
}

/// The words for people in an error that is JSON. The rest is for programs, and can name the user's account.
/// `None` if there are no such words.
pub(crate) fn words_of(error: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(error).ok()?;
    let error = &answer["error"];
    let words = [
        &error["message"],
        error, // Ollama
        &answer["message"],
        &answer["detail"], // NVIDIA
        &answer["title"],
    ];
    let words = words.into_iter().find_map(Value::as_str)?;
    // NVIDIA ends with the number of the account.
    let words = words.split(" for account ").next().unwrap_or(words);

    // OpenRouter only passes on what somebody else answered, and that is the part that helps.
    let metadata = &error["metadata"];
    let Some(name) = metadata["provider_name"].as_str() else {
        return Some(words.to_owned());
    };
    let inner = metadata["raw"].as_str().and_then(words_of);
    Some(match inner {
        Some(inner) => format!("{words} ({name}: {inner})"),
        None => format!("{words} ({name})"),
    })
}

/// How long to wait, if the error itself says so. Google writes it like `"34.5s"`.
pub(crate) fn asked_wait(error: &Value) -> Option<Duration> {
    let mut details = error["details"].as_array()?.iter();
    let delay = details.find_map(|detail| detail["retryDelay"].as_str())?;
    let seconds = delay.strip_suffix('s')?.parse().ok()?;
    Duration::try_from_secs_f64(seconds).ok()
}

/// Takes a part out of an event, for example `/candidates/0`. A part that is not there is `Null`. Writing
/// `event["candidates"][0]` instead would stop the program in that case.
pub(crate) fn take(event: &mut Value, path: &str) -> Value {
    event.pointer_mut(path).map(Value::take).unwrap_or_default()
}

/// Marks a reply with where it came from, because no other model can use it. `without_earlier` says that the
/// service refused what was kept before.
pub(crate) fn keep(
    service: Service,
    model: &str,
    reply: Option<Value>,
    without_earlier: bool,
) -> Value {
    let mut data = json!({ "service": service, "model": model, "reply": reply });
    if without_earlier {
        data["without_earlier"] = json!(true);
    }
    data
}

/// DeepSeek ignores its thinking as long as there are no tools. With tools it must have all of it.
pub(crate) fn needs_all(request: &ChatRequest, plan: &Plan) -> bool {
    !request.tools.is_empty() && !plan.is_disabled()
}

const MADE_UP: &str = "made_up_";

/// For a call without an id. No two of them are the same, because some services refuse that.
pub(crate) fn made_up_id() -> String {
    format!("{MADE_UP}{}", Uuid::new_v4().simple())
}

/// The id, if the service gave one.
pub(crate) fn given_id(id: &str) -> Option<&str> {
    (!id.starts_with(MADE_UP)).then_some(id)
}

/// The input that a model wrote as text. Nothing means an empty object.
pub(crate) fn input_from(text: &str) -> Value {
    if text.trim().is_empty() {
        return json!({});
    }
    serde_json::from_str(text).unwrap_or_else(|_| json!(text))
}

/// The input of an earlier call, for the services that accept only an object there.
pub(crate) fn as_object(input: &Value) -> Value {
    if input.is_object() {
        input.clone()
    } else {
        json!({ "not_readable": input })
    }
}

/// Every message to send, and the reply that was kept with it if this model needs that back (THK-04).
///
/// Thinking that was refused once is never sent again, although newer thinking is. Claude checks that no
/// piece in the middle is missing, so the newest mark counts for everything before it.
pub(crate) fn with_kept<'a>(
    request: &'a ChatRequest,
    service: Service,
    plan: &Plan,
) -> Vec<(&'a ChatMessage, Option<&'a Value>)> {
    let own = |message: &'a ChatMessage| {
        let data = message.reasoning.as_ref()?;
        let same = data["service"] == json!(service) && data["model"] == request.model;
        same.then_some(data)
    };
    let marked = |message| own(message).is_some_and(|data| data["without_earlier"] == true);
    let first = request.messages.iter().rposition(marked).unwrap_or(0);
    let sends = !plan.without_kept && (service != Service::DeepSeek || needs_all(request, plan));
    let messages = request.messages.iter().enumerate();
    messages
        .map(|(position, message)| {
            let data = own(message).filter(|_| sends && position >= first);
            let reply = data.and_then(|data| data.get("reply"));
            (message, reply.filter(|reply| !reply.is_null()))
        })
        .collect()
}
