//! Anthropic's "Messages" format.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::reader::{End, Reader, parse, problem, take, with_kept};
use crate::thinking::{Plan, Setting};
use crate::{
    ChatMessage, ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, Usage,
};

/// The version of the format that this file was written for.
pub(crate) const VERSION: &str = "2026-10-21";
/// Anthropic wants a limit in every request, and counts the thinking as part of it. Every model it offers
/// allows at least twice as much as this, and a spoken turn needs far less.
const USUAL_LIMIT: u32 = 32_000;

pub(crate) fn body(request: &ChatRequest, plan: &Plan) -> Value {
    let mut system = Vec::new();
    let mut messages = Vec::new();
    let last_part_changes = request
        .messages
        .last()
        .is_some_and(|last| last.apart.is_some());
    let mark = json!({ "type": "ephemeral" });
    for (message, kept) in with_kept(request, Service::Anthropic, plan) {
        let role = match message.role {
            ChatRole::System => {
                system.push(message.text.as_str());
                continue;
            }
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        let content = match kept {
            Some(blocks) => blocks.clone(),
            None => content(message),
        };
        messages.push(json!({ "role": role, "content": content }));
    }
    // Without a mark Claude would read the whole conversation anew in every turn, at the full price. It keeps
    // everything up to there for 5 minutes. What changes in every turn must come after the mark, because
    // keeping costs more than reading.
    if last_part_changes {
        mark_what_stays(&mut messages, &mark);
    }
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_output_tokens.unwrap_or(USUAL_LIMIT),
        "messages": messages,
        "stream": true,
    });
    if !last_part_changes {
        body["cache_control"] = mark;
    }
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

/// Two blocks, if a part is kept apart. Claude compares whole blocks with what it still has.
fn content(message: &ChatMessage) -> Value {
    let Some(apart) = &message.apart else {
        return json!(message.text);
    };
    let texts = [&message.text, apart].into_iter();
    let blocks = texts.filter(|text| !text.is_empty()); // an empty one is refused
    blocks
        .map(|text| json!({ "type": "text", "text": text }))
        .collect()
}

/// Puts the mark on the last block before the part that changes.
fn mark_what_stays(messages: &mut [Value], mark: &Value) {
    let Some((last, earlier)) = messages.split_last_mut() else {
        return;
    };
    let last = last["content"].as_array_mut();
    if let Some([stays, _]) = last.map(Vec::as_mut_slice) {
        stays["cache_control"] = mark.clone();
    } else if let Some(before) = earlier.last_mut()
        && let Some(text) = before["content"].as_str()
    {
        before["content"] = json!([{ "type": "text", "text": text, "cache_control": mark }]);
    }
}

#[derive(Default)]
pub(crate) struct Reply {
    /// The parts of the reply, by their numbers.
    blocks: BTreeMap<u64, Value>,
    usage: Usage,
}

impl Reply {
    fn count(&mut self, usage: &Value) {
        if let Some(rest) = usage["input_tokens"].as_u64() {
            let count = |name: &str| usage[name].as_u64().unwrap_or_default();
            let cached = count("cache_read_input_tokens");
            let stored = count("cache_creation_input_tokens");
            self.usage.cached_input_tokens = cached;
            self.usage.stored_input_tokens = stored;
            self.usage.input_tokens = rest + cached + stored; // here `input_tokens` is only the rest
        }
        if let Some(output) = usage["output_tokens"].as_u64() {
            self.usage.output_tokens = output;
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
                end.usage = Some(self.usage);
            }
            "message_stop" => end.complete = true,
            "error" => {
                let error = &event["error"];
                let kind = error["type"].as_str().unwrap_or_default();
                return Err(problem(kind, error));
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
