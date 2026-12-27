//! OpenAI's older format, "Chat Completions", which most other services copied.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::prices::from_dollars;
use crate::reader::{End, Reader, parse, problem, with_kept};
use crate::thinking::{Plan, Setting};
use crate::{ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, Usage};

/// The field in which a service needs its thinking back. DeepSeek's is kept, but not sent before
/// there are tools (M5.1).
fn field_to_keep(service: Service) -> Option<&'static str> {
    match service {
        Service::DeepSeek | Service::MiniMax => Some("reasoning_content"),
        Service::OpenRouter => Some("reasoning_details"),
        _ => None,
    }
}

/// OpenRouter offers the models of many companies. These never show the thinking itself, only summaries.
fn shows_only_summaries(service: Service, model: &str) -> bool {
    let model = model.trim_start_matches('~');
    let company = model.starts_with("anthropic/") || model.starts_with("google/gemini");
    service == Service::OpenRouter && company
}

pub(crate) fn body(request: &ChatRequest, service: Service, plan: &Plan) -> Value {
    let messages = with_kept(request, service, plan).into_iter();
    let messages = messages.map(|(message, kept)| {
        if let Some(reply) = kept {
            return reply.clone();
        }
        let role = match message.role {
            ChatRole::System => "system",
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        json!({ "role": role, "content": message.whole() })
    });
    let mut body = json!({
        "model": request.model,
        "messages": messages.collect::<Vec<_>>(),
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    match &plan.setting {
        Some(Setting::Effort(effort)) if service == Service::OpenRouter => {
            body["reasoning"] = json!({ "effort": effort });
        }
        Some(Setting::Effort(effort)) => body["reasoning_effort"] = json!(effort),
        Some(Setting::Type(kind)) => body["thinking"] = json!({ "type": kind }),
        Some(Setting::EnableThinking(on)) => {
            body["chat_template_kwargs"] = json!({ "enable_thinking": on });
        }
        None => {}
    }
    if let Some(limit) = request.max_output_tokens {
        body["max_tokens"] = json!(limit);
    }
    body
}

pub(crate) struct Reply {
    to_keep: Option<&'static str>,
    only_summaries: bool,
    /// OpenRouter says what each reply cost.
    reports_cost: bool,
    text: String,
    thought: String,
    details: Vec<Value>,
}

impl Reply {
    pub fn new(service: Service, model: &str) -> Reply {
        Reply {
            to_keep: field_to_keep(service),
            only_summaries: shows_only_summaries(service, model),
            reports_cost: service == Service::OpenRouter,
            text: String::new(),
            thought: String::new(),
            details: Vec::new(),
        }
    }
}

/// One piece of a reply. Fields that Hobha does not use are ignored.
#[derive(Debug, Deserialize)]
struct Chunk {
    choices: Option<Vec<Choice>>,
    usage: Option<TokenCount>,
    error: Option<Value>,
    /// Where MiniMax says that something went wrong.
    base_resp: Option<Value>,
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
    /// Thoughts, as NVIDIA, DeepSeek and MiniMax call them.
    reasoning_content: Option<String>,
    /// Thoughts, as Ollama and OpenRouter call them. A service that sends both means the same by them.
    reasoning: Option<String>,
    reasoning_details: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct TokenCount {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    // Other services can mean anything by the names below, so any `Value` is accepted here.
    #[serde(default)]
    prompt_tokens_details: Value,
    /// OpenRouter's own, in dollars, with the next two fields.
    #[serde(default)]
    cost: Value,
    /// The user has saved a key of another service at OpenRouter, which that service charges for.
    #[serde(default)]
    is_byok: Value,
    #[serde(default)]
    cost_details: Value,
}

impl TokenCount {
    fn cost(&self) -> Option<u64> {
        let elsewhere = if self.is_byok == true {
            self.cost_details["upstream_inference_cost"].as_f64()?
        } else {
            0.0
        };
        from_dollars(self.cost.as_f64()? + elsewhere)
    }
}

/// MiniMax has numbers of its own for what can go wrong. 0 means that nothing did.
fn minimax_problem(answer: &Value) -> Option<ProviderError> {
    let message = answer["status_msg"].as_str().unwrap_or_default().to_owned();
    match answer["status_code"].as_u64()? {
        0 => None,
        1002 | 1039 | 1041 => Some(ProviderError::RateLimited { retry_after: None }),
        1004 | 2049 => Some(ProviderError::KeyRefused),
        1008 | 2053 => Some(ProviderError::NoCredit(message)),
        _ => Some(ProviderError::Broken(message)),
    }
}

impl Reader for Reply {
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError> {
        let chunk: Chunk = parse(event)?;
        if let Some(error) = chunk.error {
            let kind = error["type"].as_str().unwrap_or_default();
            return Err(problem(kind, &error));
        }
        if let Some(problem) = chunk.base_resp.as_ref().and_then(minimax_problem) {
            return Err(problem);
        }
        let mut items = Vec::new();
        for choice in chunk.choices.unwrap_or_default() {
            let delta = choice.delta;
            let details = delta.reasoning_details.unwrap_or_default();
            let marked = |detail: &Value| detail["type"] == "reasoning.summary";
            let is_summary = self.only_summaries || details.iter().any(marked);
            let thought = delta.reasoning_content.filter(|text| !text.is_empty());
            if let Some(thought) = thought.or(delta.reasoning) {
                self.thought.push_str(&thought);
                items.push(if is_summary {
                    StreamItem::SummaryDelta(thought)
                } else {
                    StreamItem::ThoughtDelta(thought)
                });
            }
            if let Some(text) = delta.content {
                self.text.push_str(&text);
                items.push(StreamItem::TextDelta(text));
            }
            self.details.extend(details);
            if let Some(reason) = choice.finish_reason {
                end.stopped = Some(match reason.as_str() {
                    "stop" => StopReason::Finished,
                    "length" => StopReason::TooLong,
                    "content_filter" => StopReason::Filtered,
                    _ => StopReason::Other(reason),
                });
            }
        }
        if let Some(usage) = chunk.usage {
            let cost = usage.cost().filter(|_| self.reports_cost);
            let part = |name: &str| usage.prompt_tokens_details[name].as_u64();
            end.usage = Some(Usage {
                input_tokens: usage.prompt_tokens,
                cached_input_tokens: part("cached_tokens").unwrap_or_default(),
                stored_input_tokens: part("cache_write_tokens").unwrap_or_default(),
                output_tokens: usage.completion_tokens,
                cost_micros: cost,
            });
        }
        Ok(items)
    }

    fn reply_to_keep(&mut self) -> Option<Value> {
        let field = self.to_keep?;
        let value = match field {
            "reasoning_details" if !self.details.is_empty() => json!(self.details),
            "reasoning_content" if !self.thought.is_empty() => json!(self.thought),
            _ => return None,
        };
        let mut reply = json!({ "role": "assistant", "content": self.text });
        reply[field] = value;
        Some(reply)
    }
}
