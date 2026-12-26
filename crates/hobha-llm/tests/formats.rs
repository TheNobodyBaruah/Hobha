//! OpenAI, Anthropic and Gemini, each in its own format (LLM-02).
//!
//! The replies were written by hand from the official descriptions of December 2026. They were not recorded from
//! the real services.

mod common;

use common::*;
use hobha_llm::*;
use serde_json::{Value, json};

/// Puts the events into the form in which they travel.
fn events(events: &[Value]) -> String {
    let events = events.iter().map(|event| format!("data: {event}\n\n"));
    ok(&events.collect::<String>())
}

/// Makes a request, and gives back what the service was sent.
async fn sent_to(service: Service, request: ChatRequest) -> Value {
    body_of(&talk(service, ok(""), request).await.1)
}

fn openai_reply() -> String {
    let reasoning = json!({ "type": "reasoning", "id": "rs_1", "encrypted_content": "ENC",
        "summary": [{ "type": "summary_text", "text": "Tea." }] });
    let message = json!({ "type": "message", "id": "msg_1", "role": "assistant", "phase": "final_answer",
        "content": [{ "type": "output_text", "text": "Tea 🍵, please." }] });
    events(&[
        json!({ "type": "response.created", "response": {} }),
        json!({ "type": "response.reasoning_summary_part.added", "summary_index": 0 }),
        json!({ "type": "response.reasoning_summary_text.delta", "summary_index": 0, "delta": "Tea." }),
        json!({ "type": "response.reasoning_summary_part.added", "summary_index": 1 }),
        json!({ "type": "response.reasoning_summary_text.delta", "summary_index": 1, "delta": "Sure." }),
        json!({ "type": "response.output_item.done", "item": reasoning }),
        json!({ "type": "response.output_text.delta", "delta": "Tea 🍵, " }),
        json!({ "type": "response.output_text.delta", "delta": "please." }),
        json!({ "type": "response.output_item.done", "item": message }),
        json!({ "type": "response.completed",
            "response": { "usage": { "input_tokens": 21, "output_tokens": 34 } } }),
    ])
}

fn anthropic_reply() -> String {
    let delta = |index: u64, delta: Value| json!({ "type": "content_block_delta", "index": index, "delta": delta });
    let start = |index: u64, block: Value| json!({ "type": "content_block_start", "index": index, "content_block": block });
    events(&[
        json!({ "type": "message_start", "message": { "usage": { "input_tokens": 1,
            "cache_creation_input_tokens": 5, "cache_read_input_tokens": 15, "output_tokens": 2 } } }),
        start(
            0,
            json!({ "type": "thinking", "thinking": "", "signature": "" }),
        ),
        json!({ "type": "ping" }),
        delta(
            0,
            json!({ "type": "thinking_delta", "thinking": "Tea.\n\n" }),
        ),
        delta(0, json!({ "type": "thinking_delta", "thinking": "Sure." })),
        delta(0, json!({ "type": "signature_delta", "signature": "SIG" })),
        json!({ "type": "content_block_stop", "index": 0 }),
        start(1, json!({ "type": "redacted_thinking", "data": "HIDDEN" })),
        start(2, json!({ "type": "text", "text": "" })),
        delta(2, json!({ "type": "text_delta", "text": "Tea 🍵, " })),
        delta(2, json!({ "type": "text_delta", "text": "please." })),
        json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" }, "usage": { "output_tokens": 34 } }),
        json!({ "type": "message_stop" }),
    ])
}

fn gemini_reply() -> String {
    let piece = |parts: Value| {
        json!({ "candidates": [{ "content": { "role": "model", "parts": parts } }],
        "usageMetadata": { "promptTokenCount": 21, "candidatesTokenCount": 1 } })
    };
    events(&[
        piece(json!([{ "text": "Tea.\n\n", "thought": true }])),
        piece(json!([{ "text": "Sure.", "thought": true }])),
        piece(json!([{ "text": "Tea 🍵, " }])),
        piece(json!([{ "text": "please." }])),
        // The signature may come at the end, in a part without any text.
        json!({ "candidates": [{ "content": { "parts": [{ "text": "", "thoughtSignature": "SIG" }] },
                "finishReason": "STOP" }],
            "usageMetadata": { "promptTokenCount": 21, "candidatesTokenCount": 4, "thoughtsTokenCount": 30 } }),
    ])
}

fn replies() -> [(Service, String); 3] {
    [
        (Service::OpenAi, openai_reply()),
        (Service::Anthropic, anthropic_reply()),
        (Service::Gemini, gemini_reply()),
    ]
}

#[tokio::test]
async fn llm_02_all_formats_give_the_same_reply() {
    for (service, reply) in replies() {
        let (items, _) = talk(service, reply, request("m")).await;
        assert_eq!(text_of(&items), "Tea 🍵, please.", "{service:?}");
        // THK-01: these services never show the thinking itself. THK-03: it is not part of the text.
        let summary = items.iter().filter_map(|item| match item {
            Ok(StreamItem::SummaryDelta(text)) => Some(text.as_str()),
            Ok(StreamItem::ThoughtDelta(_)) => panic!("{service:?} calls a summary raw"),
            _ => None,
        });
        assert_eq!(summary.collect::<String>(), "Tea.\n\nSure.", "{service:?}");
        let [.., usage, Ok(StreamItem::ReasoningData(_)), done] = &items[..] else {
            panic!("{service:?}: {items:?}")
        };
        let Ok(StreamItem::Usage(usage)) = usage else {
            panic!("{service:?}: {items:?}")
        };
        let counted = (usage.input_tokens, usage.output_tokens); // with the thinking
        assert_eq!(counted, (21, 34), "{service:?}");
        assert_eq!(done, &Ok(StreamItem::Done(StopReason::Finished)));
    }
}

#[tokio::test]
async fn llm_02_openai_is_asked_in_its_own_format() {
    let (_, sent) = talk(Service::OpenAi, openai_reply(), request("gpt-x")).await;
    assert!(sent.starts_with("POST /v1/responses HTTP/1.1"), "{sent}");
    // THK-07: and no thinking setting. The owner decided that OpenAI keeps no copy.
    let expected = json!({
        "model": "gpt-x",
        "instructions": "You like tea.",
        "input": [
            { "role": "user", "content": "Hello." },
            { "role": "assistant", "content": "Good morning." },
            { "role": "user", "content": "Tea or coffee?" },
        ],
        "stream": true,
        "store": false,
    });
    assert_eq!(body_of(&sent), expected);
}

#[tokio::test]
async fn llm_02_anthropic_is_asked_in_its_own_format() {
    let (_, sent) = talk(Service::Anthropic, anthropic_reply(), request("claude-x")).await;
    assert!(sent.starts_with("POST /v1/messages HTTP/1.1"), "{sent}");
    assert!(sent.contains("anthropic-version: 2026-10-21"), "{sent}");
    let expected = json!({
        "model": "claude-x",
        "max_tokens": 32_000,
        "system": "You like tea.",
        "messages": [
            { "role": "user", "content": "Hello." },
            { "role": "assistant", "content": "Good morning." },
            { "role": "user", "content": "Tea or coffee?" },
        ],
        "stream": true,
        "cache_control": { "type": "ephemeral" },
    });
    assert_eq!(body_of(&sent), expected);
}

#[tokio::test]
async fn llm_02_gemini_is_asked_in_its_own_format() {
    // Google's own list of models writes the name like this.
    for model in ["gemini-x", "models/gemini-x"] {
        let (_, sent) = talk(Service::Gemini, gemini_reply(), request(model)).await;
        let line = "POST /v1/models/gemini-x:streamGenerateContent?alt=sse HTTP/1.1";
        assert_eq!(sent.lines().next(), Some(line));
        let expected = json!({
            "systemInstruction": { "parts": [{ "text": "You like tea." }] },
            "contents": [
                { "role": "user", "parts": [{ "text": "Hello." }] },
                { "role": "model", "parts": [{ "text": "Good morning." }] },
                { "role": "user", "parts": [{ "text": "Tea or coffee?" }] },
            ],
        });
        assert_eq!(body_of(&sent), expected);
    }
}

#[tokio::test]
async fn llm_02_the_longest_reply_is_sent_when_asked_for() {
    let request = || ChatRequest {
        max_output_tokens: Some(500),
        ..request("m")
    };
    let openai = sent_to(Service::OpenAi, request()).await;
    assert_eq!(openai["max_output_tokens"], 500);
    assert_eq!(
        sent_to(Service::Anthropic, request()).await["max_tokens"],
        500
    );
    let gemini = sent_to(Service::Gemini, request()).await;
    assert_eq!(
        gemini["generationConfig"],
        json!({ "maxOutputTokens": 500 })
    );
}

/// Exactly as it was received, because these services check it.
#[tokio::test]
async fn thk_04_the_same_model_gets_its_reply_back_unchanged() {
    for (service, reply) in replies() {
        let (items, _) = talk(service, reply, request("m")).await;
        let data = kept(&items).unwrap();
        let sent = sent_to(service, request_with("m", data)).await;
        let (given, expected) = match service {
            Service::OpenAi => (
                json!([sent["input"][1], sent["input"][2]]),
                json!([
                    { "type": "reasoning", "id": "rs_1", "encrypted_content": "ENC",
                      "summary": [{ "type": "summary_text", "text": "Tea." }] },
                    { "type": "message", "id": "msg_1", "role": "assistant", "phase": "final_answer",
                      "content": [{ "type": "output_text", "text": "Tea 🍵, please." }] },
                ]),
            ),
            Service::Anthropic => (
                sent["messages"][1].clone(),
                json!({ "role": "assistant", "content": [
                    { "type": "thinking", "thinking": "Tea.\n\nSure.", "signature": "SIG" },
                    { "type": "redacted_thinking", "data": "HIDDEN" },
                    { "type": "text", "text": "Tea 🍵, please." },
                ] }),
            ),
            _ => (
                sent["contents"][1].clone(),
                json!({ "role": "model", "parts": [
                    { "text": "Tea.\n\nSure.", "thought": true },
                    { "text": "Tea 🍵, please." },
                    { "text": "", "thoughtSignature": "SIG" },
                ] }),
            ),
        };
        assert_eq!(given, expected, "{service:?}");
    }
}

/// It would be refused there, or tell one company what a model of another one thought.
#[tokio::test]
async fn thk_04_no_other_model_or_service_gets_the_data() {
    for (service, reply) in replies() {
        let (items, _) = talk(service, reply, request("m")).await;
        let data = kept(&items).unwrap();
        for other in Service::ALL {
            let model = if other == service { "another" } else { "m" };
            let sent = sent_to(other, request_with(model, data.clone())).await;
            assert_eq!(
                sent,
                sent_to(other, request(model)).await,
                "{service:?} to {other:?}"
            );
        }
    }
}

/// This must not happen, but a new version of Hobha could change what an old conversation is sent. Then the
/// conversation has to go on without the old thinking.
#[tokio::test]
async fn thk_04_after_a_refusal_older_thinking_is_never_sent_again() {
    for ((service, reply), status) in
        replies()
            .into_iter()
            .zip(["404 Not Found", "400 Bad Request", "400 Bad Request"])
    {
        let old = kept(&talk(service, reply.clone(), request("m")).await.0).unwrap();
        let has_thinking = |sent: &str| ["SIG", "ENC"].iter().any(|data| sent.contains(data));
        let refusal = error(status, "", "bound to a different conversation");
        let (address, server) = serve_each(vec![refusal, reply.clone(), reply]).await;
        let provider = Provider::new(service, &address, Some(ApiKey::new(KEY))).unwrap();

        let items = ask(&provider, request_with("m", old.clone())).await;
        assert_eq!(text_of(&items), "Tea 🍵, please.", "{service:?}");
        let new = kept(&items).unwrap();
        let mut next = request_with("m", old);
        next.messages.push(ChatMessage {
            reasoning: Some(new),
            ..ChatMessage::new(ChatRole::Assistant, "Tea 🍵, please.")
        });
        next.messages.push(ChatMessage::new(ChatRole::User, "Why?"));
        ask(&provider, next).await;

        let sent = server.await.unwrap();
        assert!(has_thinking(&sent[0]), "{service:?}");
        assert!(!has_thinking(&sent[1]), "{service:?}");
        // The third has the new thinking, and in place of the old one only the words.
        assert!(has_thinking(&sent[2]), "{service:?}");
        assert!(sent[2].contains("Good morning."), "{service:?}");
    }
}

/// The mark must not get lost when the new reply has no thinking of its own.
#[tokio::test]
async fn thk_04_a_refusal_is_remembered_without_new_thinking() {
    let block = json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "Tea" } });
    let plain = events(&[
        block,
        json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } }),
    ]);
    let [_, (_, reply), _] = replies();
    let old = kept(&talk(Service::Anthropic, reply, request("m")).await.0).unwrap();
    let refusal = error("400 Bad Request", "", "no");
    let (address, server) = serve_each(vec![refusal, plain.clone(), plain]).await;
    let provider = Provider::new(Service::Anthropic, &address, None).unwrap();
    let mark = kept(&ask(&provider, request_with("m", old.clone())).await).unwrap();
    let mut next = request_with("m", old);
    next.messages.push(ChatMessage {
        reasoning: Some(mark),
        ..ChatMessage::new(ChatRole::Assistant, "Tea")
    });
    next.messages.push(ChatMessage::new(ChatRole::User, "Why?"));
    ask(&provider, next).await;
    let sent = body_of(&server.await.unwrap()[2]);
    assert_eq!(sent["messages"][1]["content"], "Good morning.");
    assert_eq!(sent["messages"][3]["content"], "Tea");
}

/// If it is refused without the thinking as well, something else is wrong, and the user is told.
#[tokio::test]
async fn thk_04_another_refusal_is_not_blamed_on_the_thinking() {
    let [_, (service, reply), _] = replies();
    let old = kept(&talk(service, reply, request("m")).await.0).unwrap();
    let refusal = error("400 Bad Request", "", "too long");
    let (address, server) = serve_each(vec![refusal.clone(), refusal]).await;
    let provider = Provider::new(service, &address, None).unwrap();
    let items = ask(&provider, request_with("m", old)).await;
    let refused = matches!(items[..], [Err(ProviderError::Refused { status: 400, .. })]);
    assert!(refused, "{items:?}");
    assert_eq!(server.await.unwrap().len(), 2);
}

#[tokio::test]
async fn thk_04_a_reply_without_thinking_needs_nothing_back() {
    let plain = [
        (
            Service::OpenAi,
            events(&[
                json!({ "type": "response.output_item.done", "item": { "type": "message" } }),
                json!({ "type": "response.completed", "response": {} }),
            ]),
        ),
        (
            Service::Anthropic,
            events(&[
                json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
                json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } }),
            ]),
        ),
        (
            Service::Gemini,
            events(&[
                json!({ "candidates": [{ "content": { "parts": [{ "text": "Tea" }] }, "finishReason": "STOP" }] }),
            ]),
        ),
    ];
    for (service, reply) in plain {
        let (items, _) = talk(service, reply, request("m")).await;
        assert_eq!(kept(&items), None, "{service:?}");
        assert_eq!(
            items.last(),
            Some(&Ok(StreamItem::Done(StopReason::Finished)))
        );
    }
}

/// OpenAI does not keep the reply, so an item that does not carry its thinking with it is of no use.
#[tokio::test]
async fn thk_04_openai_items_without_their_content_are_not_kept() {
    let item = |item: Value| json!({ "type": "response.output_item.done", "item": item });
    let reply = events(&[
        item(json!({ "type": "reasoning", "id": "rs_1", "summary": [] })),
        item(json!({ "type": "message", "id": "msg_1", "phase": "final_answer" })),
        json!({ "type": "response.completed", "response": {} }),
    ]);
    let (items, _) = talk(Service::OpenAi, reply, request("m")).await;
    assert_eq!(kept(&items), None);
}

/// Postgres refuses this character, and data that is sent back must not be changed.
#[tokio::test]
async fn hist_01_data_that_cannot_be_saved_is_left_out() {
    let part = json!({ "text": "a\u{0}b", "thoughtSignature": "SIG" });
    let reply = events(&[
        json!({ "candidates": [{ "content": { "parts": [part] }, "finishReason": "STOP" }] }),
    ]);
    let (items, _) = talk(Service::Gemini, reply, request("m")).await;
    assert_eq!(text_of(&items), "ab");
    assert_eq!(kept(&items), None);
}

#[tokio::test]
async fn llm_02_the_reason_for_stopping_is_understood() {
    let openai = |reason: &str| json!({ "type": "response.incomplete", "response": { "incomplete_details": { "reason": reason } } });
    let anthropic =
        |reason: &str| json!({ "type": "message_delta", "delta": { "stop_reason": reason } });
    let gemini = |reason: &str| json!({ "candidates": [{ "finishReason": reason }] });
    let other = StopReason::Other("tired".into());
    for (service, event, expected) in [
        (
            Service::OpenAi,
            openai("max_output_tokens"),
            StopReason::TooLong,
        ),
        (
            Service::OpenAi,
            openai("content_filter"),
            StopReason::Filtered,
        ),
        (Service::OpenAi, openai("tired"), other.clone()),
        (
            Service::Anthropic,
            anthropic("max_tokens"),
            StopReason::TooLong,
        ),
        (
            Service::Anthropic,
            anthropic("refusal"),
            StopReason::Filtered,
        ),
        (Service::Anthropic, anthropic("tired"), other.clone()),
        (Service::Gemini, gemini("MAX_TOKENS"), StopReason::TooLong),
        (Service::Gemini, gemini("SAFETY"), StopReason::Filtered),
        (Service::Gemini, gemini("tired"), other),
        (
            Service::Gemini,
            json!({ "promptFeedback": { "blockReason": "SAFETY" } }),
            StopReason::Filtered,
        ),
    ] {
        let (items, _) = talk(service, events(&[event]), request("m")).await;
        assert_eq!(
            items.last(),
            Some(&Ok(StreamItem::Done(expected))),
            "{service:?}"
        );
    }
}

#[tokio::test]
async fn run_10_errors_inside_a_reply_are_understood() {
    let busy = ProviderError::Busy("Too much".into());
    let limited = ProviderError::RateLimited { retry_after: None };
    let openai = |code: &str| json!({ "type": "response.failed", "response": { "error": { "code": code, "message": "Too much" } } });
    let anthropic =
        |kind: &str| json!({ "type": "error", "error": { "type": kind, "message": "Too much" } });
    let gemini = |status: &str| json!({ "error": { "status": status, "message": "Too much" } });
    for (service, event, expected) in [
        (Service::OpenAi, openai("server_error"), &busy),
        (Service::OpenAi, openai("server_is_overloaded"), &busy),
        (Service::OpenAi, openai("rate_limit_exceeded"), &limited),
        (Service::OpenAi, openai("slow_down"), &limited),
        (Service::Anthropic, anthropic("overloaded_error"), &busy),
        (Service::Anthropic, anthropic("rate_limit_error"), &limited),
        (Service::Gemini, gemini("UNAVAILABLE"), &busy),
        (Service::Gemini, gemini("RESOURCE_EXHAUSTED"), &limited),
    ] {
        let (items, _) = talk(service, events(&[event]), request("m")).await;
        assert_eq!(items, [Err(expected.clone())], "{service:?}");
    }
}

#[tokio::test]
async fn run_10_gemini_calls_a_wrong_key_a_bad_request() {
    let body = json!({ "error": { "code": 400, "details": [{ "reason": "API_KEY_INVALID" }] } });
    let response = error("400 Bad Request", "", &body.to_string());
    let (items, _) = talk(Service::Gemini, response, request("m")).await;
    assert_eq!(items, [Err(ProviderError::KeyRefused)]);
}

/// Whatever a service sends, Hobha must neither stop nor take it for a complete reply.
#[tokio::test]
async fn llm_02_strange_events_do_no_harm() {
    let strange = [
        json!(null),
        json!("text"),
        json!([1, 2]),
        json!({}),
        json!({ "type": 5, "candidates": [], "choices": [] }),
        json!({ "candidates": "x", "usageMetadata": 5 }),
        json!({ "candidates": [{ "content": "x" }] }),
        json!({ "candidates": [{ "content": { "parts": [5, "x", null, { "text": 5 }] } }] }),
        json!({ "type": "content_block_start", "index": 0, "content_block": "x" }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": "x" } }),
        json!({ "type": "content_block_delta", "index": 9, "delta": 5 }),
        json!({ "type": "message_delta" }),
        json!({ "type": "message_start" }),
        json!({ "type": "response.output_item.done" }),
        json!({ "type": "response.output_text.delta", "delta": 5 }),
    ];
    for service in Service::ALL {
        for event in &strange {
            let reply = events(&[event.clone(), event.clone()]);
            let (items, _) = talk(service, reply, request("m")).await;
            assert!(
                matches!(items.last(), Some(Err(ProviderError::Broken(_)))),
                "{service:?} after {event}: {items:?}"
            );
        }
    }
}
