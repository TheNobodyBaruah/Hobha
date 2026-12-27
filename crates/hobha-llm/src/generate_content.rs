//! Google's "generateContent" format, for Gemini.

use serde_json::{Value, json};

use crate::reader::{End, Reader, parse, problem, take, with_kept};
use crate::thinking::{Plan, Setting};
use crate::{ChatRequest, ChatRole, ProviderError, Service, StopReason, StreamItem, Usage};

const SIGNATURE: &str = "thoughtSignature";

pub(crate) fn body(request: &ChatRequest, plan: &Plan) -> Value {
    let mut system = Vec::new();
    let mut contents = Vec::new();
    for (message, kept) in with_kept(request, Service::Gemini, plan) {
        let own = json!([{ "text": message.whole() }]);
        let role = match message.role {
            ChatRole::System => {
                system.push(json!({ "text": message.text }));
                continue;
            }
            ChatRole::User => "user",
            ChatRole::Assistant => "model",
        };
        let parts = kept.cloned().unwrap_or(own);
        contents.push(json!({ "role": role, "parts": parts }));
    }
    let mut body = json!({ "contents": contents });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": system });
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

    fn reply_to_keep(&mut self) -> Option<Value> {
        let signed = self.parts.iter().any(|part| part.get(SIGNATURE).is_some());
        signed.then(|| Value::Array(std::mem::take(&mut self.parts)))
    }
}
