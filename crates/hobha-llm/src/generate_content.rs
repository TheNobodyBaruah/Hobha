//! Google's "generateContent" format, for Gemini.

use serde_json::{Value, json};

use crate::reader::{
    End, Reader, as_object, given_id, made_up_id, parse, problem, take, with_kept,
};
use crate::thinking::{Plan, Setting};
use crate::{
    ChatMessage, ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, ToolCall,
    Usage,
};

const SIGNATURE: &str = "thoughtSignature";
/// Google's own word for a signature that is missing.
const NO_SIGNATURE: &str = "skip_thought_signature_validator";

pub(crate) fn body(request: &ChatRequest, plan: &Plan) -> Value {
    let mut system = Vec::new();
    let mut contents = Vec::new();
    for (message, kept) in with_kept(request, Service::Gemini, plan) {
        let role = match message.role {
            ChatRole::System => {
                system.push(json!({ "text": message.text }));
                continue;
            }
            ChatRole::User => "user",
            ChatRole::Assistant => "model",
        };
        let parts = kept.cloned();
        let parts = parts.unwrap_or_else(|| parts_of(message));
        contents.push(json!({ "role": role, "parts": parts }));
    }
    let mut body = json!({ "contents": contents });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": system });
    }
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|tool| {
            json!({ "name": tool.name, "description": tool.description, "parametersJsonSchema": tool.input })
        });
        body["tools"] = json!([{ "functionDeclarations": tools.collect::<Value>() }]);
    }
    if plan.forbids_calls(request) {
        body["toolConfig"] = json!({ "functionCallingConfig": { "mode": "NONE" } });
    }
    if let Some(Setting::Effort(level)) = &plan.setting {
        body["generationConfig"]["thinkingConfig"]["thinkingLevel"] = json!(level);
    }
    if plan.summary {
        body["generationConfig"]["thinkingConfig"]["includeThoughts"] = json!(true);
    }
    if let Some(limit) = request.max_output_tokens {
        body["generationConfig"]["maxOutputTokens"] = json!(limit);
    }
    body
}

fn parts_of(message: &ChatMessage) -> Value {
    let with_id = |mut call: Value, id: &str| {
        // Without one, Google finds the answer to a call by its place.
        if let Some(id) = given_id(id) {
            call["id"] = json!(id);
        }
        call
    };
    let mut parts = Vec::new();
    for result in &message.results {
        let kind = if result.failed { "error" } else { "result" };
        let response = json!({ "name": result.name, "response": { kind: result.text } });
        parts.push(json!({ "functionResponse": with_id(response, &result.id) }));
    }
    let text = message.whole();
    if !text.is_empty() || (message.results.is_empty() && message.calls.is_empty()) {
        parts.push(json!({ "text": text }));
    }
    for (n, call) in message.calls.iter().enumerate() {
        let sent = json!({ "name": call.name, "args": as_object(&call.input) });
        let mut part = json!({ "functionCall": with_id(sent, &call.id) });
        // The newest models refuse a call without a signature. Only what was kept has a real one.
        if n == 0 {
            part[SIGNATURE] = json!(NO_SIGNATURE);
        }
        parts.push(part);
    }
    Value::Array(parts)
}

#[derive(Default)]
pub(crate) struct Reply {
    parts: Vec<Value>,
}

impl Reply {
    /// Pieces of plain text become one part. A part with a signature stays as it is, because the
    /// signature belongs to exactly that part.
    fn add(&mut self, part: Value) {
        if let Some(last) = self.parts.last_mut() {
            let plain = |part: &Value| part["text"].is_string() && part.get(SIGNATURE).is_none();
            if plain(last) && plain(&part) && last["thought"] == part["thought"] {
                let text = |part: &Value| part["text"].as_str().unwrap_or_default().to_owned();
                last["text"] = json!(text(last) + &text(&part));
                return;
            }
        }
        self.parts.push(part);
    }
}

impl Reader for Reply {
    fn read(&mut self, event: &str, end: &mut End) -> Result<Vec<StreamItem>, ProviderError> {
        let mut event: Value = parse(event)?;
        if event["error"].is_object() {
            let error = &event["error"];
            let kind = error["status"].as_str().unwrap_or_default();
            return Err(problem(kind, error));
        }
        let mut items = Vec::new();
        // Hobha never asks for more than one answer.
        let mut answer = take(&mut event, "/candidates/0");
        if let Value::Array(parts) = take(&mut answer, "/content/parts") {
            for part in parts {
                if let Some(text) = part["text"].as_str() {
                    let text = text.to_owned();
                    items.push(if part["thought"] == true {
                        StreamItem::SummaryDelta(text)
                    } else {
                        StreamItem::TextDelta(text)
                    });
                }
                if part["functionCall"].is_object() {
                    items.push(StreamItem::CallBegins);
                }
                self.add(part);
            }
        }
        if let Some(reason) = answer["finishReason"].as_str() {
            end.stopped = Some(match reason {
                "STOP" => StopReason::Finished,
                "MAX_TOKENS" => StopReason::TooLong,
                "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII"
                | "ESCALATION" => StopReason::Filtered,
                other => StopReason::Other(other.to_owned()),
            });
        }
        // Then there is no answer at all.
        if event["promptFeedback"]["blockReason"].is_string() {
            end.stopped = Some(StopReason::Filtered);
        }
        let usage = &event["usageMetadata"];
        if usage.is_object() {
            let count = |name: &str| usage[name].as_u64().unwrap_or_default();
            end.usage = Some(Usage {
                input_tokens: count("promptTokenCount"),
                cached_input_tokens: count("cachedContentTokenCount"),
                stored_input_tokens: 0, // Google does not say
                output_tokens: count("candidatesTokenCount") + count("thoughtsTokenCount"),
                cost_micros: None,
            });
        }
        Ok(items)
    }

    fn calls(&mut self) -> Vec<ToolCall> {
        let calls = self.parts.iter().map(|part| &part["functionCall"]);
        let calls = calls.filter(|call| call.is_object()).map(|call| {
            let input = &call["args"];
            ToolCall {
                id: call["id"].as_str().map_or_else(made_up_id, str::to_owned),
                name: call["name"].as_str().unwrap_or_default().to_owned(),
                input: if input.is_null() {
                    json!({})
                } else {
                    input.clone()
                },
            }
        });
        calls.collect()
    }

    fn reply_to_keep(&mut self) -> Option<Value> {
        let signed = self.parts.iter().any(|part| part.get(SIGNATURE).is_some());
        signed.then(|| Value::Array(std::mem::take(&mut self.parts)))
    }
}
