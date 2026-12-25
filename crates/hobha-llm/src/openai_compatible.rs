use std::net::IpAddr;
use std::time::Duration;

use async_stream::try_stream;
use futures::StreamExt;
use reqwest::header::RETRY_AFTER;
use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode, Url};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::sse::SseReader;
use crate::{
    ApiKey, ChatProvider, ChatRequest, ProviderError, ReplyStream, StopReason, StreamItem, Usage,
};

const CHAT: &str = "/chat/completions";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest silence allowed. A busy provider may take a while before the first word.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(120);
/// Enough of a provider's error message to understand it.
const ERROR_LENGTH: usize = 500;

/// Any service that offers OpenAI's "Chat Completions" format, such as NVIDIA NIM or Ollama.
#[derive(Debug, Clone)]
pub struct OpenAiCompatible {
    client: Client,
    url: Url,
    key: Option<ApiKey>,
    silence_limit: Duration,
}

/// The part of a provider's address that stays the same. Its documentation often shows the whole address,
/// with the ending that is added here.
#[must_use]
pub fn base_address(address: &str) -> &str {
    let address = address.trim().trim_end_matches('/');
    address
        .strip_suffix(CHAT)
        .unwrap_or(address)
        .trim_end_matches('/')
}

impl OpenAiCompatible {
    /// `address` is the part before `/chat/completions`, or all of it. `key` is not needed for a model running on
    /// this computer.
    pub fn new(address: &str, key: Option<ApiKey>) -> Result<OpenAiCompatible, ProviderError> {
        OpenAiCompatible::with_silence_limit(address, key, SILENCE_TIMEOUT)
    }

    /// The same, with another limit for how long the provider may send nothing.
    pub fn with_silence_limit(
        address: &str,
        key: Option<ApiKey>,
        silence_limit: Duration,
    ) -> Result<OpenAiCompatible, ProviderError> {
        let url = format!("{}{CHAT}", base_address(address));
        let url = Url::parse(&url).map_err(|_| ProviderError::BadAddress)?;
        // A password or a key in the address would be saved and shown with it (SEC-01).
        let has_secret = !url.username().is_empty() || url.password().is_some();
        if has_secret || url.query().is_some() || url.fragment().is_some() {
            return Err(ProviderError::BadAddress);
        }
        let this_computer = is_this_computer(&url);
        match url.scheme() {
            "https" => {}
            "http" if key.is_none() || this_computer => {}
            "http" => return Err(ProviderError::NotEncrypted),
            _ => return Err(ProviderError::BadAddress),
        }
        // A redirect could lead the key or the conversation to somewhere the user never chose.
        let mut client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(silence_limit);
        if this_computer {
            client = client.no_proxy();
        }
        let client = client.build().map_err(|error| unavailable(&error))?;
        Ok(OpenAiCompatible {
            client,
            url,
            key,
            silence_limit,
        })
    }

    async fn send(&self, request: &ChatRequest) -> Result<Response, ProviderError> {
        let mut post = self.client.post(self.url.clone()).json(&body(request));
        if let Some(key) = &self.key {
            post = post.bearer_auth(key.reveal());
        }
        let response = post.send().await.map_err(|error| {
            // Being unable to connect in time is something else than a model that stays silent.
            if error.is_timeout() && !error.is_connect() {
                ProviderError::Silent(self.silence_limit)
            } else {
                unavailable(&error)
            }
        })?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        Err(match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ProviderError::KeyRefused,
            StatusCode::TOO_MANY_REQUESTS => ProviderError::RateLimited {
                retry_after: retry_after(&response),
            },
            StatusCode::NOT_FOUND => {
                let text = response.text().await.unwrap_or_default();
                ProviderError::NotFound(self.readable(&text))
            }
            _ if status.is_server_error() => ProviderError::Busy(status.to_string()),
            _ => {
                let text = response.text().await.unwrap_or_default();
                ProviderError::Refused {
                    status: status.as_u16(),
                    message: self.readable(&text),
                }
            }
        })
    }

    /// Text from the provider that is safe to show: without the key, and not too long.
    fn readable(&self, text: &str) -> String {
        let text = match &self.key {
            Some(key) => key.hide_in(text),
            None => text.to_owned(),
        };
        text.chars().take(ERROR_LENGTH).collect()
    }
}

impl ChatProvider for OpenAiCompatible {
    fn stream(&self, request: ChatRequest) -> ReplyStream {
        let provider = self.clone();
        // `yield` hands one item to the reader, and waits until it asks for the next.
        let items = try_stream! {
            let mut pieces = provider.send(&request).await?.bytes_stream();
            let mut reader = SseReader::default();
            let mut stopped = None;
            'reply: while let Some(piece) = pieces.next().await {
                let piece = match piece {
                    Ok(piece) => piece,
                    Err(_) if stopped.is_some() => break, // nothing important was lost
                    Err(error) if error.is_timeout() => {
                        Err(ProviderError::Silent(provider.silence_limit))?
                    }
                    Err(error) => Err(ProviderError::Broken(describe(&error)))?,
                };
                let lines = reader
                    .push(&piece)
                    .map_err(|_| ProviderError::Broken("a line is too long".into()))?;
                for line in lines {
                    if line == "[DONE]" {
                        break 'reply;
                    }
                    let chunk: Chunk = serde_json::from_str(&line)
                        .map_err(|error| ProviderError::Broken(provider.readable(&error.to_string())))?;
                    if let Some(error) = chunk.error {
                        let message = error["message"].as_str().unwrap_or("no reason given");
                        Err(ProviderError::Broken(provider.readable(message)))?;
                    }
                    for choice in chunk.choices {
                        if let Some(thought) = clean(choice.delta.reasoning_content) {
                            yield StreamItem::ThoughtDelta(thought);
                        }
                        if let Some(text) = clean(choice.delta.content) {
                            yield StreamItem::TextDelta(text);
                        }
                        if let Some(reason) = choice.finish_reason {
                            stopped = Some(stop_reason(reason));
                        }
                    }
                    if let Some(usage) = chunk.usage {
                        yield StreamItem::Usage(Usage {
                            input_tokens: usage.prompt_tokens,
                            output_tokens: usage.completion_tokens,
                        });
                    }
                }
            }
            // Without a reason for stopping, half a sentence would look like a finished one.
            let reason = stopped
                .ok_or_else(|| ProviderError::Broken("it ended without a reason".into()))?;
            yield StreamItem::Done(reason);
        };
        items.boxed()
    }
}

/// One piece of a reply. Fields that Hobha does not use are ignored.
#[derive(Debug, Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
    usage: Option<TokenCount>,
    error: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Delta {
    content: Option<String>,
    reasoning_content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenCount {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
}

fn body(request: &ChatRequest) -> Value {
    let mut body = json!({
        "model": request.model,
        "messages": request.messages,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if let Some(effort) = &request.reasoning_effort {
        body["reasoning_effort"] = json!(effort);
    }
    if let Some(limit) = request.max_output_tokens {
        body["max_tokens"] = json!(limit);
    }
    body
}

/// Removes the invisible "null" character, which Postgres refuses. `None` if nothing is left.
fn clean(text: Option<String>) -> Option<String> {
    let text = text?.replace('\0', "");
    if text.is_empty() { None } else { Some(text) }
}

fn stop_reason(reason: String) -> StopReason {
    match reason.as_str() {
        "stop" => StopReason::Finished,
        "length" => StopReason::TooLong,
        "content_filter" => StopReason::Filtered,
        _ => StopReason::Other(reason),
    }
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds = response.headers().get(RETRY_AFTER)?.to_str().ok()?;
    seconds.parse().ok().map(Duration::from_secs)
}

fn is_this_computer(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let number = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || number.parse().is_ok_and(|ip: IpAddr| ip.is_loopback())
}

fn unavailable(error: &reqwest::Error) -> ProviderError {
    ProviderError::Unavailable(describe(error))
}

/// The whole chain of causes, because the first one alone says little.
fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text = format!("{text}: {error}");
        cause = error.source();
    }
    text
}
