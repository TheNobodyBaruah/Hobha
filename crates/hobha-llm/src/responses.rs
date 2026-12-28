//! OpenAI's "Responses" format.

use serde_json::{Value, json};

use crate::reader::{End, Reader, as_object, input_from, parse, problem, with_kept};
use crate::thinking::{Plan, Setting};
use crate::{
    ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, ToolCall, Usage,
};

pub(crate) fn body(request: &ChatRequest, plan: &Plan) -> Value {
    let mut instructions = Vec::new();
    let mut input = Vec::new();
    for (message, kept) in with_kept(request, Service::OpenAi, plan) {
        let role = match message.role {
            ChatRole::System => {
                instructions.push(message.text.as_str());
                continue;
            }
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        for result in &message.results {
            input.push(json!({ "type": "function_call_output", "call_id": result.id, "output": result.text }));
        }
        // One reply can be several things here, such as its thinking and its message.
        if let Some(Value::Array(output)) = kept {
            input.extend(output.iter().cloned());
            continue;
        }
        let text = message.whole();
        if !text.is_empty() || (message.results.is_empty() && message.calls.is_empty()) {
            input.push(json!({ "role": role, "content": text }));
        }
        for call in &message.calls {
            input.push(
                json!({ "type": "function_call", "call_id": call.id, "name": call.name,
                "arguments": as_object(&call.input).to_string() }),
            );
        }
    }
    let mut body = json!({
        "model": request.model,
        "instructions": instructions.join("\n\n"),
        "input": input,
        "stream": true,
        // OpenAI would otherwise keep each reply for at least 30 days. This changes neither its cache
        // nor the price.
        "store": false,
    });
    if !request.tools.is_empty() {
        // `strict` would allow only schemas in which every field is required.
        let tools = request.tools.iter().map(|tool| {
            json!({ "type": "function", "name": tool.name, "description": tool.description,
                "parameters": tool.input, "strict": false })
        });
        body["tools"] = tools.collect();
    }
    if plan.forbids_calls(request) {
        body["tool_choice"] = json!("none");
    }
    if let Some(Setting::Effort(effort)) = &plan.setting {
        body["reasoning"]["effort"] = json!(effort);
    }
    if plan.summary {
        body["reasoning"]["summary"] = json!("auto");
    }
    if let Some(limit) = request.max_output_tokens {
        body["max_output_tokens"] = json!(limit);
    }
    body
}

#[derive(Default)]
pub(crate) struct Reply {
    /// Everything the reply is made of, complete and in order.
    output: Vec<Value>,
}

impl Reader for Reply {
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError> {
        let event: Value = parse(event)?;
        let delta = || event["delta"].as_str().unwrap_or_default().to_owned();
        let item = match event["type"].as_str().unwrap_or_default() {
            // When a model declines to answer, that is what it says.
            "response.output_text.delta" | "response.refusal.delta" => {
                StreamItem::TextDelta(delta())
            }
            "response.reasoning_summary_text.delta" => StreamItem::SummaryDelta(delta()),
            // Only other services that use this format show the thinking itself.
            "response.reasoning_text.delta" => StreamItem::ThoughtDelta(delta()),
            // A summary has several parts, and nothing else tells them apart.
            "response.reasoning_summary_part.added" if event["summary_index"] != 0 => {
                StreamItem::SummaryDelta("\n\n".into())
            }
            "response.output_item.done" => {
                let is_call = event["item"]["type"] == "function_call";
                self.output.push(event["item"].clone());
                return Ok(is_call
                    .then_some(StreamItem::CallBegins)
                    .into_iter()
                    .collect());
            }
            "response.completed" => {
                finish(&event["response"], StopReason::Finished, end);
                return Ok(Vec::new());
            }
            "response.incomplete" => {
                let response = &event["response"];
                let reason = response["incomplete_details"]["reason"].as_str();
                let reason = match reason.unwrap_or("incomplete") {
                    "max_output_tokens" => StopReason::TooLong,
                    "content_filter" => StopReason::Filtered,
                    other => StopReason::Other(other.to_owned()),
                };
                finish(response, reason, end);
                return Ok(Vec::new());
            }
            "response.failed" => return Err(failure(&event["response"]["error"])),
            "error" if event["error"].is_object() => return Err(failure(&event["error"])),
            "error" => return Err(failure(&event)),
            _ => return Ok(Vec::new()), // OpenAI adds new kinds of events now and then
        };
        Ok(vec![item])
    }

    fn calls(&mut self) -> Vec<ToolCall> {
        let calls = self
            .output
            .iter()
            .filter(|item| item["type"] == "function_call");
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let calls = calls.map(|item| ToolCall {
            id: text(&item["call_id"]),
            name: text(&item["name"]),
            input: input_from(&text(&item["arguments"])),
        });
        calls.collect()
    }

    fn reply_to_keep(&mut self) -> Option<Value> {
        // `phase` says whether a message was the answer or only an announcement. It must not get lost.
        let needed = |item: &Value| item["type"] == "reasoning" || item["phase"].is_string();
        let needed = self.output.iter().any(needed);
        // OpenAI does not keep the reply, so its thinking has to come with it, encrypted.
        let lost =
            |item: &Value| item["type"] == "reasoning" && !item["encrypted_content"].is_string();
        let usable = !self.output.iter().any(lost);
        (needed && usable).then(|| Value::Array(std::mem::take(&mut self.output)))
    }
}

fn finish(response: &Value, reason: StopReason, end: &mut End) {
    let count = |name: &str| response["usage"][name].as_u64();
    if let (Some(input_tokens), Some(output_tokens)) =
        (count("input_tokens"), count("output_tokens"))
    {
        let details = &response["usage"]["input_tokens_details"];
        let part = |name: &str| details[name].as_u64().unwrap_or_default();
        end.usage = Some(Usage {
            input_tokens,
            cached_input_tokens: part("cached_tokens"),
            stored_input_tokens: part("cache_write_tokens"),
            output_tokens,
            cost_micros: None,
        });
    }
    end.stopped = Some(reason);
    end.complete = true;
}

fn failure(error: &Value) -> ProviderError {
    let kind = error["code"].as_str().unwrap_or_default();
    problem(kind, error)
}
