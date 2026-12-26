//! Anthropic's "Messages" format.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::reader::{End, Reader, kept, parse, problem, take};
use crate::thinking::{Plan, Setting};
use crate::{ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, Usage};

/// The version of the format that this file was written for.
pub(crate) const VERSION: &str = "2026-10-21";
/// Anthropic wants a limit in every request, and counts the thinking as part of it. Every model it offers
/// allows at least twice as much as this, and a spoken turn needs far less.
const USUAL_LIMIT: u32 = 32_000;

pub(crate) fn body(request: &ChatRequest, plan: &Plan) -> Value {
    let mut system = Vec::new();
    let mut messages = Vec::new();
    for message in &request.messages {
        let role = match message.role {
            ChatRole::System => {
                system.push(message.text.as_str());
                continue;
            }
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        let content = match kept(message, Service::Anthropic, &request.model) {
            Some(blocks) => blocks.clone(),
            None => json!(message.text),
        };
        messages.push(json!({ "role": role, "content": content }));
    }
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_output_tokens.unwrap_or(USUAL_LIMIT),
        "messages": messages,
        "stream": true,
    });
    if !system.is_empty() {
        body["system"] = json!(system.join("\n\n"));
    }
    // Asking for a summary where there will be no thinking is an error here.
    if plan.summary {
        body["thinking"] = json!({ "type": "adaptive", "display": "summarized" });
    }
    match &plan.setting {
        Some(Setting::Effort(effort)) => body["output_config"] = json!({ "effort": effort }),
        Some(Setting::Type(kind)) => body["thinking"] = json!({ "type": kind }),
        Some(Setting::EnableThinking(_)) | None => {}
    }
    body
}

#[derive(Default)]
pub(crate) struct Reply {
    /// The parts of the reply, by their numbers.
    blocks: BTreeMap<u64, Value>,
    input_tokens: u64,
    output_tokens: u64,
}

impl Reply {
    fn count(&mut self, usage: &Value) {
        // What was read from the cache, or put into it, is not part of `input_tokens`.
        let parts = [
            "input_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ];
        if usage["input_tokens"].is_u64() {
            let parts = parts.iter().filter_map(|part| usage[part].as_u64());
            self.input_tokens = parts.sum();
        }
        if let Some(output) = usage["output_tokens"].as_u64() {
            self.output_tokens = output;
        }
    }

    /// Adds to a part, and says what the user should see of it.
    fn add(&mut self, index: u64, delta: &Value) -> Option<StreamItem> {
        let block = self.blocks.get_mut(&index)?;
        let field = match delta["type"].as_str()? {
            "text_delta" => "text",
            "thinking_delta" => "thinking",
            "signature_delta" => "signature",
            _ => return None,
        };
        let more = delta[field].as_str()?;
        let block = block.as_object_mut()?;
        let so_far = block.get(field).and_then(Value::as_str);
        let all = format!("{}{more}", so_far.unwrap_or_default());
        block.insert(field.to_owned(), json!(all));
        match field {
            "text" => Some(StreamItem::TextDelta(more.to_owned())),
            "thinking" => Some(StreamItem::SummaryDelta(more.to_owned())),
            _ => None,
        }
    }
}

impl Reader for Reply {
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError> {
        let mut event: Value = parse(event)?;
        let index = event["index"].as_u64().unwrap_or_default();
        let mut items = Vec::new();
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => self.count(&event["message"]["usage"]),
            "content_block_start" => {
                self.blocks
                    .insert(index, take(&mut event, "/content_block"));
            }
            "content_block_delta" => items.extend(self.add(index, &event["delta"])),
            "message_delta" => {
                self.count(&event["usage"]);
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    end.stopped = Some(match reason {
                        "end_turn" | "stop_sequence" => StopReason::Finished,
                        "max_tokens" | "model_context_window_exceeded" => StopReason::TooLong,
                        "refusal" => StopReason::Filtered,
                        other => StopReason::Other(other.to_owned()),
                    });
                }
                end.usage = Some(Usage {
                    input_tokens: self.input_tokens,
                    output_tokens: self.output_tokens,
                });
            }
            "message_stop" => end.complete = true,
            "error" => {
                let error = &event["error"];
                let kind = error["type"].as_str().unwrap_or_default();
                return Err(problem(kind, error["message"].as_str()));
            }
            _ => {} // such as `ping`. New kinds may come at any time
        }
        Ok(items)
    }

    fn reply_to_keep(&mut self) -> Option<Value> {
        // Some thinking comes encrypted, as `redacted_thinking`, and is needed all the same.
        let thinks = |block: &Value| {
            let kind = block["type"].as_str().unwrap_or_default();
            matches!(kind, "thinking" | "redacted_thinking")
        };
        let needed = self.blocks.values().any(thinks);
        needed.then(|| Value::Array(std::mem::take(&mut self.blocks).into_values().collect()))
    }
}
