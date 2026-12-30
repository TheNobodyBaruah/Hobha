use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_stream::try_stream;
use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode, Url};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::prices;
use crate::reader::{
    End, Reader, asked_wait, is_too_long, keep, needs_all, no_credit, take, with_kept, words_of,
};
use crate::service::Format;
use crate::sizes::{self, Window};
use crate::sse::SseReader;
use crate::thinking::{Known, Plan, Setting, from_ollama, listed};
use crate::{
    ApiKey, ChatProvider, ChatRequest, ModelAbilities, ProviderError, ReplyStream, Service,
    StopReason, StreamItem, Thinking, ToolCall, Usage, chat_completions, generate_content,
    messages, responses,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest silence allowed. A busy provider may take a while before the first word.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(120);
/// How long Ollama may take to say what a model can do. It only has to read a file.
const ABOUT_TIMEOUT: Duration = Duration::from_secs(5);
/// Enough of a provider's error message to understand it.
const ERROR_LENGTH: usize = 500;

/// A service at one address, with one key. All rules that keep the key safe are here, and so they are the
/// same for every service (SEC-01).
#[derive(Debug, Clone)]
pub struct Provider {
    client: Client,
    service: Service,
    address: Url,
    key: Option<ApiKey>,
    silence_limit: Duration,
    /// OpenAI refused to show summaries to this user. Every copy of this provider knows it.
    no_summaries: Arc<AtomicBool>,
}

/// The part of a provider's address that stays the same. Its documentation often shows the whole address,
/// with the ending that is added here.
#[must_use]
pub fn base_address(address: &str) -> &str {
    let address = address.trim().trim_end_matches('/');
    address
        .strip_suffix("/chat/completions")
        .unwrap_or(address)
        .trim_end_matches('/')
}

impl Provider {
    /// `address` is usually the one that `service` has itself. `key` is not needed for a model running on this
    /// computer.
    pub fn new(
        service: Service,
        address: &str,
        key: Option<ApiKey>,
    ) -> Result<Provider, ProviderError> {
        Provider::with_silence_limit(service, address, key, SILENCE_TIMEOUT)
    }

    /// The same, with another limit for how long the provider may send nothing.
    pub fn with_silence_limit(
        service: Service,
        address: &str,
        key: Option<ApiKey>,
        silence_limit: Duration,
    ) -> Result<Provider, ProviderError> {
        let address = Url::parse(base_address(address)).map_err(|_| ProviderError::BadAddress)?;
        // A password or a key in the address would be saved and shown with it (SEC-01).
        let has_secret = !address.username().is_empty() || address.password().is_some();
        if has_secret || address.query().is_some() || address.fragment().is_some() {
            return Err(ProviderError::BadAddress);
        }
        let this_computer = is_this_computer(&address);
        match address.scheme() {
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
        Ok(Provider {
            client,
            service,
            address,
            key,
            silence_limit,
            no_summaries: Arc::default(),
        })
    }

    /// What this model can do about its thinking. Only Ollama is asked. For all others it is in a file, so
    /// no key is needed for this.
    pub async fn abilities(&self, model: &str) -> ModelAbilities {
        ModelAbilities::new(self.known(model).await.as_ref())
    }

    async fn known(&self, model: &str) -> Option<Known> {
        if self.service != Service::Ollama {
            return listed(self.service, model).cloned();
        }
        let url = self.ollama("show");
        let ask = async {
            let answer = self.send(url, &json!({ "model": model })).await.ok()?;
            from_ollama(&answer.json().await.ok()?)
        };
        timeout(ABOUT_TIMEOUT, ask).await.ok()?
    }

    async fn size(&self, model: &str) -> Window {
        let guess = if is_this_computer(&self.address) {
            Window::ON_THIS_COMPUTER
        } else {
            Window::UNKNOWN
        };
        if self.service != Service::Ollama {
            return sizes::listed(self.service, model).unwrap_or(guess);
        }
        if model.ends_with("cloud") {
            return Window::UNKNOWN; // it does not run on this computer
        }
        if let Some(size) = self.loaded_size(model).await {
            return size;
        }
        // Only a loaded model says how much it really holds. The reply would load it anyway.
        let load = json!({ "model": model });
        if let Ok(answer) = self.send(self.ollama("generate"), &load).await {
            let _ = answer.bytes().await; // it is there when this has arrived
        }
        self.loaded_size(model).await.unwrap_or(guess)
    }

    /// What Ollama says about a model that is in memory. What it says about the others is what they could
    /// hold on a better computer.
    async fn loaded_size(&self, model: &str) -> Option<Window> {
        let ask = async {
            let answer = self.client.get(self.ollama("ps")).send().await.ok()?;
            answer.json::<Value>().await.ok()
        };
        let loaded = timeout(ABOUT_TIMEOUT, ask).await.ok()??;
        let name = |entry: &Value| {
            let name = entry["name"].as_str().unwrap_or_default().to_lowercase();
            let model = model.to_lowercase();
            name == model || name.strip_suffix(":latest") == Some(&*model)
        };
        let mut entries = loaded["models"].as_array()?.iter();
        let size = entries.find(|entry| name(entry))?["context_length"].as_u64()?;
        (size > 0).then_some(Window::known(size))
    }

    /// Ollama has questions of its own beside those that are the same everywhere.
    fn ollama(&self, question: &str) -> Url {
        let mut url = self.address.clone();
        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().pop().extend(["api", question]);
        }
        url
    }

    async fn plan(&self, request: &ChatRequest) -> Plan {
        if self.service == Service::Ollama && request.thinking == Thinking::Usual {
            return Plan::default(); // no need to ask
        }
        let known = self.known(&request.model).await;
        let mut plan = Plan::new(known.as_ref(), request.thinking);
        if self.no_summaries.load(Ordering::Relaxed) {
            plan.summary = false;
        }
        plan
    }

    /// Where to send a request, what to send, and who can read the answer.
    fn prepare(&self, request: &ChatRequest, plan: &Plan) -> (Url, Value, Box<dyn Reader>) {
        match self.service.format() {
            Format::Responses => (
                self.url(&["responses"]),
                responses::body(request, plan),
                Box::new(responses::Reply::default()),
            ),
            Format::Messages => (
                self.url(&["messages"]),
                messages::body(request, plan),
                Box::new(messages::Reply::default()),
            ),
            Format::GenerateContent => {
                let model = request.model.trim_start_matches("models/");
                let mut url = self.url(&["models", &format!("{model}:streamGenerateContent")]);
                url.set_query(Some("alt=sse"));
                let body = generate_content::body(request, plan);
                (url, body, Box::new(generate_content::Reply::default()))
            }
            Format::ChatCompletions => (
                self.url(&["chat", "completions"]),
                chat_completions::body(request, self.service, plan),
                Box::new(chat_completions::Reply::new(self.service, &request.model)),
            ),
        }
    }

    /// Each part is written so that it stays one part, whatever letters it has. The name of a model comes
    /// from the user, and must not be able to lead anywhere else.
    pub(crate) fn url(&self, parts: &[&str]) -> Url {
        let mut url = self.address.clone();
        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().extend(parts);
        }
        url
    }

    fn headers(&self) -> Result<HeaderMap, ProviderError> {
        let mut headers = HeaderMap::new();
        if self.service == Service::Anthropic {
            let version = HeaderValue::from_static(messages::VERSION);
            headers.insert("anthropic-version", version);
        }
        if let Some(key) = &self.key {
            let (name, value) = match self.service {
                Service::Anthropic => ("x-api-key", key.reveal().to_owned()),
                Service::Gemini => ("x-goog-api-key", key.reveal().to_owned()),
                _ => (AUTHORIZATION.as_str(), format!("Bearer {}", key.reveal())),
            };
            let value = HeaderValue::from_str(&value);
            let mut value = value.map_err(|_| ProviderError::KeyRefused)?;
            value.set_sensitive(true); // so that no library prints it
            headers.insert(name, value);
        }
        Ok(headers)
    }

    pub(crate) async fn send(&self, url: Url, body: &Value) -> Result<Response, ProviderError> {
        let post = self.client.post(url).headers(self.headers()?).json(body);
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
        let retry_after = retry_after(&response);
        Err(match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ProviderError::KeyRefused,
            _ if status.is_server_error() => ProviderError::Busy(status.to_string()),
            _ => {
                let text = response.text().await.unwrap_or_default();
                let mut answer: Value = serde_json::from_str(&text).unwrap_or_default();
                let error = take(&mut answer, "/error");
                match status {
                    _ if status == StatusCode::PAYMENT_REQUIRED || no_credit(&error) => {
                        let message = error["message"].as_str().map(str::to_owned);
                        ProviderError::NoCredit(message.unwrap_or(text))
                    }
                    StatusCode::TOO_MANY_REQUESTS => ProviderError::RateLimited {
                        retry_after: retry_after.or_else(|| asked_wait(&error)),
                    },
                    StatusCode::NOT_FOUND => ProviderError::NotFound(text),
                    // Google answers a wrong key as it answers any other mistake.
                    _ if text.contains("API_KEY_INVALID") => ProviderError::KeyRefused,
                    _ if is_too_long(&text) => ProviderError::TooLong(text),
                    _ => ProviderError::Refused {
                        status: status.as_u16(),
                        message: text,
                    },
                }
            }
        })
    }

    /// OpenAI shows summaries of some models only to organizations that it has verified. The answer itself is
    /// not affected, so it is worth asking again without one.
    fn refuses_summaries(&self, response: &Result<Response, ProviderError>) -> bool {
        let Err(ProviderError::Refused { message, .. }) = response else {
            return false;
        };
        self.service == Service::OpenAi && message.contains("summar")
    }

    /// Makes text from the provider safe to show: only its words, without the key, and not too long. This comes last,
    /// because Hobha looks for some answers in the whole text.
    pub(crate) fn readable(&self, error: ProviderError) -> ProviderError {
        let tidy = |text: String| -> String {
            let text = words_of(&text).unwrap_or(text);
            let text = match &self.key {
                Some(key) => key.hide_in(&text),
                None => text,
            };
            text.chars().take(ERROR_LENGTH).collect()
        };
        match error {
            ProviderError::NoCredit(text) => ProviderError::NoCredit(tidy(text)),
            ProviderError::NotFound(text) => ProviderError::NotFound(tidy(text)),
            ProviderError::Refused { status, message } => ProviderError::Refused {
                status,
                message: tidy(message),
            },
            ProviderError::TooLong(text) => ProviderError::TooLong(tidy(text)),
            ProviderError::Unavailable(text) => ProviderError::Unavailable(tidy(text)),
            ProviderError::Busy(text) => ProviderError::Busy(tidy(text)),
            ProviderError::Broken(text) => ProviderError::Broken(tidy(text)),
            other => other,
        }
    }

    /// The reply as it arrives. Its errors may still repeat the key.
    fn receive(self, request: ChatRequest) -> ReplyStream {
        // `yield` hands one item to whoever reads the stream, and waits until the next one is wanted.
        let items = try_stream! {
            let mut plan = self.plan(&request).await;
            // What a service refuses is left out, one thing at a time, and then it is asked again.
            let (response, mut reader) = loop {
                let (url, body, reader) = self.prepare(&request, &plan);
                let response = self.send(url, &body).await;
                if plan.summary && self.refuses_summaries(&response) {
                    self.no_summaries.store(true, Ordering::Relaxed);
                    plan.summary = false;
                } else if plan.forbids_calls(&request) && mentions(&response, &["tool_choice"]) {
                    plan.without_choice = true;
                } else if !request.tools.is_empty() && refuses_tools(&response) {
                    Err(ProviderError::NoTools)?;
                } else if matches!(
                    response,
                    // Old data that a service no longer knows can also count as "not found".
                    Err(ProviderError::Refused { .. } | ProviderError::NotFound(_))
                ) && sends_kept(&request, self.service, &plan)
                {
                    plan.without_kept = true;
                    if self.service == Service::DeepSeek {
                        plan.setting = Some(Setting::disabled()); // then it does not miss anything
                    }
                } else {
                    break (response, reader);
                }
            };
            let mut pieces = response?.bytes_stream();
            let mut lines = SseReader::default();
            let mut end = End::default();
            'reply: while let Some(piece) = pieces.next().await {
                let piece = match piece {
                    Ok(piece) => piece,
                    Err(_) if end.stopped.is_some() => break, // nothing important was lost
                    Err(error) if error.is_timeout() => {
                        Err(ProviderError::Silent(self.silence_limit))?
                    }
                    Err(error) => Err(ProviderError::Broken(describe(&error)))?,
                };
                let events = lines
                    .push(&piece)
                    .map_err(|_| ProviderError::Broken("a line is too long".into()))?;
                for event in events {
                    if event == "[DONE]" {
                        break 'reply;
                    }
                    for item in reader.read(&event, &mut end)? {
                        if let Some(item) = clean(item) {
                            yield item;
                        }
                    }
                    if end.complete {
                        break 'reply;
                    }
                }
            }
            // A whole reply without a count still has a cost, even if it is not known (RUN-09).
            let usage = end.usage.or(end.stopped.as_ref().map(|_| Usage::default()));
            if let Some(mut usage) = usage {
                let listed = || prices::cost(self.service, &request.model, &usage);
                usage.cost_micros = usage.cost_micros.or_else(listed);
                yield StreamItem::Usage(usage);
            }
            let reason = end
                .stopped
                .ok_or_else(|| ProviderError::Broken("it ended without a reason".into()))?;
            let mut calls = reader.calls();
            let wanted = request.may_call && !request.tools.is_empty();
            let cut_off = reason != StopReason::Finished;
            // A call that nobody will answer must not be sent back either.
            let reply = if !calls.is_empty() && (cut_off || !wanted) {
                calls.clear();
                None
            } else {
                reader.reply_to_keep().filter(can_be_saved)
            };
            let reason = if calls.is_empty() { reason } else { StopReason::UsesTools };
            for call in calls {
                yield StreamItem::ToolCall(ToolCall {
                    id: call.id.replace('\0', ""),
                    name: call.name.replace('\0', ""),
                    input: without_null(call.input),
                });
            }
            if reply.is_some() || plan.without_kept {
                let data = keep(self.service, &request.model, reply, plan.without_kept);
                yield StreamItem::ReasoningData(data);
            }
            yield StreamItem::Done(reason);
        };
        items.boxed()
    }
}

impl ChatProvider for Provider {
    fn stream(&self, request: ChatRequest) -> ReplyStream {
        let provider = self.clone();
        let items = self.clone().receive(request);
        // The one place that every error passes, so that none can be forgotten.
        items
            .map(move |item| item.map_err(|error| provider.readable(error)))
            .boxed()
    }

    fn price_is_known(&self, model: &str) -> bool {
        prices::is_known(self.service, model)
    }

    fn cost_of(&self, model: &str, usage: &Usage) -> Option<u64> {
        prices::cost(self.service, model, usage)
    }

    fn window<'a>(&'a self, model: &'a str) -> BoxFuture<'a, Window> {
        self.size(model).boxed()
    }
}

/// Removes the invisible "null" character, which Postgres refuses. `None` if nothing is left.
fn clean(item: StreamItem) -> Option<StreamItem> {
    let tidy = |text: String| Some(text.replace('\0', "")).filter(|text| !text.is_empty());
    match item {
        StreamItem::TextDelta(text) => tidy(text).map(StreamItem::TextDelta),
        StreamItem::ThoughtDelta(text) => tidy(text).map(StreamItem::ThoughtDelta),
        StreamItem::SummaryDelta(text) => tidy(text).map(StreamItem::SummaryDelta),
        other => Some(other),
    }
}

/// The same for everything that a model wrote for a tool.
fn without_null(input: Value) -> Value {
    let tidy = |text: String| text.replace('\0', "");
    match input {
        Value::String(text) => Value::String(tidy(text)),
        Value::Array(list) => list.into_iter().map(without_null).collect(),
        Value::Object(fields) => {
            let fields = fields.into_iter();
            Value::Object(
                fields
                    .map(|(name, value)| (tidy(name), without_null(value)))
                    .collect(),
            )
        }
        other => other,
    }
}

/// Data that is sent back must not be changed, so a "null" character cannot be taken out of it. Going
/// without the data is better than a conversation that cannot be saved.
fn can_be_saved(reply: &Value) -> bool {
    !reply.to_string().contains("\\u0000")
}

fn sends_kept(request: &ChatRequest, service: Service, plan: &Plan) -> bool {
    let messages = with_kept(request, service, plan);
    let says_what_is_missing =
        service == Service::DeepSeek && needs_all(request, plan) && !plan.without_kept;
    says_what_is_missing || messages.iter().any(|(_, kept)| kept.is_some())
}

/// Was the request refused with one of these words?
fn mentions(response: &Result<Response, ProviderError>, words: &[&str]) -> bool {
    let Err(ProviderError::Refused { message, .. } | ProviderError::NotFound(message)) = response
    else {
        return false;
    };
    let message = message.to_lowercase();
    words.iter().any(|words| message.contains(words))
}

/// Does the service say that this model cannot use tools at all?
fn refuses_tools(response: &Result<Response, ProviderError>) -> bool {
    let words = [
        "support tool",         // Ollama, OpenRouter
        "support function",     // "does not support function calling"
        "tool choice requires", // vLLM, which NVIDIA and others use
        "tools are not supported",
        "tools is not supported",
        "tool use is not supported",
        "tool calling is not supported",
        "function calling is not",
    ];
    mentions(response, &words)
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
