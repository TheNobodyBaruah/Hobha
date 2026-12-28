//! Tools in all four formats (LLM-02, TOOL-01). The replies were written by hand from the official descriptions of
//! December 2026. They were not recorded from the real services.

mod common;

use common::*;
use hobha_llm::*;
use serde_json::{Value, json};

const ALL: [Service; 5] = [
    Service::OpenAi,
    Service::Anthropic,
    Service::Gemini,
    Service::DeepSeek,
    Service::Other,
];

fn events(events: &[Value]) -> String {
    let events = events.iter().map(|event| format!("data: {event}\n\n"));
    ok(&events.collect::<String>())
}

fn with_tools(model: &str) -> ChatRequest {
    let tool = |name: &str| ToolSpec {
        name: name.into(),
        description: format!("Does {name}."),
        input: json!({ "type": "object", "properties": { "q": { "type": "string" } } }),
    };
    ChatRequest {
        tools: vec![tool("find"), tool("read")],
        may_call: true,
        ..request(model)
    }
}

fn openai(first_arguments: &str, end: &str) -> String {
    let done = |item: Value| json!({ "type": "response.output_item.done", "item": item });
    let call = |id: &str, name: &str, arguments: &str| {
        done(
            json!({ "type": "function_call", "id": format!("fc_{id}"), "call_id": id,
            "name": name, "arguments": arguments, "status": "completed" }),
        )
    };
    events(&[
        done(
            json!({ "type": "reasoning", "id": "rs_1", "encrypted_content": "ENC", "summary": [] }),
        ),
        json!({ "type": "response.output_text.delta", "delta": "Let me look." }),
        done(
            json!({ "type": "message", "role": "assistant", "phase": "commentary",
            "content": [{ "type": "output_text", "text": "Let me look." }] }),
        ),
        call("c1", "find", first_arguments),
        call("c2", "read", ""),
        json!({ "type": end, "response": { "incomplete_details": { "reason": "max_output_tokens" } } }),
    ])
}

fn anthropic(first_arguments: &str, end: &str) -> String {
    let start = |index: u64, block: Value| json!({ "type": "content_block_start", "index": index, "content_block": block });
    let delta = |index: u64, delta: Value| json!({ "type": "content_block_delta", "index": index, "delta": delta });
    let (one, two) = first_arguments.split_at(4);
    events(&[
        start(
            0,
            json!({ "type": "thinking", "thinking": "", "signature": "SIG" }),
        ),
        start(1, json!({ "type": "text", "text": "" })),
        delta(1, json!({ "type": "text_delta", "text": "Let me look." })),
        start(
            2,
            json!({ "type": "tool_use", "id": "c1", "name": "find", "input": {} }),
        ),
        delta(2, json!({ "type": "input_json_delta", "partial_json": "" })),
        delta(
            2,
            json!({ "type": "input_json_delta", "partial_json": one }),
        ),
        delta(
            2,
            json!({ "type": "input_json_delta", "partial_json": two }),
        ),
        start(
            3,
            json!({ "type": "tool_use", "id": "c2", "name": "read", "input": {} }),
        ),
        json!({ "type": "message_delta", "delta": { "stop_reason": end }, "usage": { "output_tokens": 3 } }),
        json!({ "type": "message_stop" }),
    ])
}

fn gemini(first_arguments: &str, end: &str) -> String {
    let args: Value = serde_json::from_str(first_arguments).unwrap_or_default();
    let piece = |parts: Value| json!({ "candidates": [{ "content": { "role": "model", "parts": parts } }] });
    events(&[
        piece(json!([{ "text": "Let me " }])),
        piece(json!([{ "text": "look." }])),
        piece(
            json!([{ "functionCall": { "id": "c1", "name": "find", "args": args }, "thoughtSignature": "SIG" }]),
        ),
        piece(json!([{ "functionCall": { "id": "c2", "name": "read" } }])),
        json!({ "candidates": [{ "finishReason": end }] }),
    ])
}

fn chat(first_arguments: &str, end: &str) -> String {
    let piece = |delta: Value| json!({ "choices": [{ "delta": delta }] });
    let (one, two) = first_arguments.split_at(4);
    events(&[
        piece(json!({ "reasoning_content": "Hmm." })),
        piece(json!({ "content": "Let me look." })),
        piece(
            json!({ "tool_calls": [{ "index": 0, "id": "c1", "type": "function",
            "function": { "name": "find", "arguments": one } }] }),
        ),
        piece(json!({ "tool_calls": [{ "index": 0, "function": { "arguments": two } }] })),
        piece(
            json!({ "tool_calls": [{ "index": 1, "id": "c2", "type": "function",
            "function": { "name": "read", "arguments": "" } }] }),
        ),
        json!({ "choices": [{ "delta": {}, "finish_reason": end }] }),
    ])
}

/// Two calls after a few words. `whole` is false if the reply reached the longest length allowed.
fn reply(service: Service, whole: bool) -> String {
    let arguments = r#"{"q":"tea"}"#;
    match service {
        Service::OpenAi if whole => openai(arguments, "response.completed"),
        Service::OpenAi => openai(arguments, "response.incomplete"),
        Service::Anthropic if whole => anthropic(arguments, "tool_use"),
        Service::Anthropic => anthropic(r#"{"q":"#, "max_tokens"),
        Service::Gemini if whole => gemini(arguments, "STOP"),
        Service::Gemini => gemini(arguments, "MAX_TOKENS"),
        _ if whole => chat(arguments, "tool_calls"),
        _ => chat(r#"{"q":"#, "length"),
    }
}

/// The same answer, with these events before its last ones.
fn with_last(whole: &str, last: usize, more: &[Value]) -> String {
    let (_, body) = whole.split_once("\r\n\r\n").unwrap();
    let mut parts: Vec<Value> = body
        .split("\n\n")
        .filter_map(|event| serde_json::from_str(event.strip_prefix("data: ")?).ok())
        .collect();
    let place = parts.len() - last;
    parts.splice(place..place, more.iter().cloned());
    events(&parts)
}

fn calls_of(items: &Items) -> Vec<ToolCall> {
    let calls = items.iter().filter_map(|item| match item {
        Ok(StreamItem::ToolCall(call)) => Some(call.clone()),
        _ => None,
    });
    calls.collect()
}

/// The next request after `items`: with what the model said, its calls, and what they gave.
fn after(request: &ChatRequest, items: &Items) -> ChatRequest {
    let calls = calls_of(items);
    let results = calls.iter().map(|call| ToolResult {
        id: call.id.clone(),
        name: call.name.clone(),
        text: format!("What {} gave.", call.name),
        failed: call.name == "read",
    });
    let mut next = request.clone();
    let answers = ChatMessage {
        results: results.collect(),
        ..ChatMessage::new(ChatRole::User, "")
    };
    next.messages.push(ChatMessage {
        reasoning: kept(items),
        calls,
        ..ChatMessage::new(ChatRole::Assistant, text_of(items))
    });
    next.messages.push(answers);
    next
}

#[tokio::test]
async fn tool_01_all_formats_give_the_same_calls() {
    for service in ALL {
        let (items, _) = talk(service, reply(service, true), with_tools("m")).await;
        assert_eq!(text_of(&items), "Let me look.", "{service:?}");
        let call = |id: &str, name: &str, input: Value| ToolCall {
            id: id.into(),
            name: name.into(),
            input,
        };
        let expected = [
            call("c1", "find", json!({ "q": "tea" })),
            call("c2", "read", json!({})),
        ];
        assert_eq!(calls_of(&items), expected, "{service:?}");
        let done = Ok(StreamItem::Done(StopReason::UsesTools));
        assert_eq!(items.last(), Some(&done), "{service:?}");
    }
}

/// ELM-05: only what was said before a certain call may count, so it must be known where each one began.
#[tokio::test]
async fn elm_05_it_is_known_which_words_came_before_a_call() {
    let with_more = |service| {
        let whole = reply(service, true);
        let more = match service {
            Service::OpenAi => {
                json!({ "type": "response.output_text.delta", "delta": "And more." })
            }
            Service::Anthropic => {
                let start = json!({ "type": "content_block_start", "index": 4,
                    "content_block": { "type": "text", "text": "" } });
                let delta = json!({ "type": "content_block_delta", "index": 4,
                    "delta": { "type": "text_delta", "text": "And more." } });
                return with_last(&whole, 2, &[start, delta]);
            }
            Service::Gemini => json!({ "candidates": [{ "content":
                { "role": "model", "parts": [{ "text": "And more." }] } }] }),
            _ => json!({ "choices": [{ "delta": { "content": "And more." } }] }),
        };
        with_last(&whole, 1, &[more])
    };
    for service in ALL {
        let (items, _) = talk(service, with_more(service), with_tools("m")).await;
        let mut said = String::new();
        let mut before_calls = Vec::new();
        for item in &items {
            match item {
                Ok(StreamItem::TextDelta(text)) => said.push_str(text),
                Ok(StreamItem::CallBegins) => before_calls.push(said.clone()),
                _ => {}
            }
        }
        assert_eq!(said, "Let me look.And more.", "{service:?}");
        assert_eq!(before_calls, ["Let me look."; 2], "{service:?}");
        assert_eq!(calls_of(&items).len(), 2, "{service:?}");
    }
}

/// Half a call could do something that the model never meant.
#[tokio::test]
async fn tool_01_no_calls_from_a_reply_that_was_cut_off() {
    for service in ALL {
        let (items, _) = talk(service, reply(service, false), with_tools("m")).await;
        assert_eq!(calls_of(&items), [], "{service:?}");
        assert_eq!(
            kept(&items),
            None,
            "{service:?}: a call without an answer is refused"
        );
        let done = Ok(StreamItem::Done(StopReason::TooLong));
        assert_eq!(items.last(), Some(&done), "{service:?}");
    }
}

/// The same when the model was told to finish now, or has no tools.
#[tokio::test]
async fn tool_02_calls_that_were_not_allowed_are_left_out() {
    for service in ALL {
        let finish = ChatRequest {
            may_call: false,
            ..with_tools("m")
        };
        for request in [finish, request("m")] {
            let (items, _) = talk(service, reply(service, true), request).await;
            assert_eq!(calls_of(&items), [], "{service:?}");
            assert_eq!(kept(&items), None, "{service:?}");
            let done = Ok(StreamItem::Done(StopReason::Finished));
            assert_eq!(items.last(), Some(&done), "{service:?}");
        }
    }
}

#[tokio::test]
async fn tool_01_each_service_is_told_about_the_tools_in_its_own_way() {
    let schema = json!({ "type": "object", "properties": { "q": { "type": "string" } } });
    let chat = json!({ "type": "function", "function":
        { "name": "find", "description": "Does find.", "parameters": schema } });
    for (service, first, none) in [
        (
            Service::OpenAi,
            json!({ "type": "function", "name": "find", "description": "Does find.",
                "parameters": schema, "strict": false }),
            json!("none"),
        ),
        (
            Service::Anthropic,
            json!({ "name": "find", "description": "Does find.", "input_schema": schema }),
            json!({ "type": "none" }),
        ),
        (
            Service::Gemini,
            json!({ "name": "find", "description": "Does find.", "parametersJsonSchema": schema }),
            json!({ "functionCallingConfig": { "mode": "NONE" } }),
        ),
        (Service::DeepSeek, chat.clone(), json!("none")),
        (Service::Other, chat, json!("none")),
    ] {
        let (list, choice) = match service {
            Service::Gemini => ("/tools/0/functionDeclarations", "toolConfig"),
            _ => ("/tools", "tool_choice"),
        };
        let sent = |request| async { body_of(&talk(service, ok(""), request).await.1) };
        let body = sent(with_tools("m")).await;
        assert_eq!(body.pointer(list).unwrap()[0], first, "{service:?}");
        assert_eq!(body.pointer(list).unwrap().as_array().unwrap().len(), 2);
        assert_eq!(body.get(choice), None, "{service:?}");

        // CTX-06: the list stays, so that the service can still use what it has read before.
        let finish = ChatRequest {
            may_call: false,
            ..with_tools("m")
        };
        let body = sent(finish).await;
        assert_eq!(body[choice], none, "{service:?}");
        assert_eq!(body.pointer(list).unwrap()[0], first, "{service:?}");

        let body = sent(request("m")).await;
        assert_eq!(
            (body.get("tools"), body.get(choice)),
            (None, None),
            "{service:?}"
        );
    }
}

#[tokio::test]
async fn thk_04_calls_go_back_exactly_as_they_came() {
    for service in ALL {
        let first = with_tools("m");
        let (items, _) = talk(service, reply(service, true), first.clone()).await;
        let (_, sent) = talk(service, ok(""), after(&first, &items)).await;
        let body = body_of(&sent);
        let expected = match service {
            Service::OpenAi => json!([
                { "type": "reasoning", "id": "rs_1", "encrypted_content": "ENC", "summary": [] },
                { "type": "message", "role": "assistant", "phase": "commentary",
                    "content": [{ "type": "output_text", "text": "Let me look." }] },
                { "type": "function_call", "id": "fc_c1", "call_id": "c1", "name": "find",
                    "arguments": "{\"q\":\"tea\"}", "status": "completed" },
                { "type": "function_call", "id": "fc_c2", "call_id": "c2", "name": "read",
                    "arguments": "", "status": "completed" },
                { "type": "function_call_output", "call_id": "c1", "output": "What find gave." },
                { "type": "function_call_output", "call_id": "c2", "output": "What read gave." },
            ]),
            Service::Anthropic => json!([
                { "role": "assistant", "content": [
                    { "type": "thinking", "thinking": "", "signature": "SIG" },
                    { "type": "text", "text": "Let me look." },
                    { "type": "tool_use", "id": "c1", "name": "find", "input": { "q": "tea" } },
                    { "type": "tool_use", "id": "c2", "name": "read", "input": {} },
                ] },
                { "role": "user", "content": [
                    { "type": "tool_result", "tool_use_id": "c1", "content": "What find gave." },
                    { "type": "tool_result", "tool_use_id": "c2", "content": "What read gave.", "is_error": true },
                ] },
            ]),
            Service::Gemini => json!([
                { "role": "model", "parts": [
                    { "text": "Let me look." },
                    { "functionCall": { "id": "c1", "name": "find", "args": { "q": "tea" } }, "thoughtSignature": "SIG" },
                    { "functionCall": { "id": "c2", "name": "read" } },
                ] },
                { "role": "user", "parts": [
                    { "functionResponse": { "id": "c1", "name": "find", "response": { "result": "What find gave." } } },
                    { "functionResponse": { "id": "c2", "name": "read", "response": { "error": "What read gave." } } },
                ] },
            ]),
            _ => {
                let call = |id: &str, name: &str, arguments: &str| json!({ "id": id, "type": "function", "function": { "name": name, "arguments": arguments } });
                // DeepSeek needs its thinking back. Its second call is repeated as it came.
                let deepseek = service == Service::DeepSeek;
                let empty = if deepseek { "" } else { "{}" };
                let mut said = json!({ "role": "assistant", "content": "Let me look.",
                    "tool_calls": [call("c1", "find", r#"{"q":"tea"}"#), call("c2", "read", empty)] });
                if deepseek {
                    said["reasoning_content"] = json!("Hmm.");
                }
                json!([
                    said,
                    { "role": "tool", "tool_call_id": "c1", "content": "What find gave." },
                    { "role": "tool", "tool_call_id": "c2", "content": "What read gave." },
                ])
            }
        };
        let mut all = ["input", "contents", "messages"].into_iter();
        let all = all.find_map(|name| body.get(name)).unwrap();
        let count = expected.as_array().unwrap().len();
        let last: Vec<_> = all
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .take(count)
            .rev()
            .collect();
        assert_eq!(json!(last), expected, "{service:?}");
    }
}

/// DeepSeek refuses a request with tools if the thinking of any earlier reply is missing.
#[tokio::test]
async fn thk_04_deepseek_gets_a_thought_with_every_reply_when_there_are_tools() {
    let (_, sent) = talk(Service::DeepSeek, ok(""), with_tools("m")).await;
    let expected =
        json!({ "role": "assistant", "content": "Good morning.", "reasoning_content": "" });
    assert_eq!(body_of(&sent)["messages"][2], expected);
    let (_, sent) = talk(Service::DeepSeek, ok(""), request("m")).await;
    let expected = json!({ "role": "assistant", "content": "Good morning." });
    assert_eq!(body_of(&sent)["messages"][2], expected);

    // If it does not accept that either, it is asked without thinking, where nothing can be missing.
    let refusal = error(
        "400 Bad Request",
        "",
        "The reasoning_content must be passed back",
    );
    let (address, server) = serve_each(vec![refusal, reply(Service::DeepSeek, true)]).await;
    let provider = Provider::new(Service::DeepSeek, &address, None).unwrap();
    let items = ask(&provider, with_tools("m")).await;
    assert_eq!(calls_of(&items).len(), 2);
    let sent = server.await.unwrap();
    assert_eq!(body_of(&sent[1])["thinking"], json!({ "type": "disabled" }));
    assert!(!sent[1].contains("reasoning_content"));
}

/// The same if nothing was kept at all, because then it is not asked a second time.
#[tokio::test]
async fn thk_04_gemini_never_gets_a_call_without_a_signature() {
    let first = with_tools("m");
    let (items, _) = talk(Service::Gemini, reply(Service::Gemini, true), first.clone()).await;
    let mut next = after(&first, &items);
    for message in &mut next.messages {
        message.reasoning = None;
    }
    let (_, sent) = talk(Service::Gemini, ok(""), next).await;
    let body = body_of(&sent);
    let parts = &body["contents"][3]["parts"];
    assert_eq!(
        parts[1]["thoughtSignature"],
        "skip_thought_signature_validator"
    );
}

/// Ollama takes no notice of `tool_choice`. A model that sees no tools answers in words.
#[tokio::test]
async fn tool_01_ollama_is_not_shown_the_tools_when_it_should_finish() {
    let finish = ChatRequest {
        may_call: false,
        ..with_tools("m")
    };
    for (request, shown) in [(finish, false), (with_tools("m"), true)] {
        let (_, sent) = talk(Service::Ollama, ok(""), request).await;
        let body = body_of(&sent);
        assert_eq!(body.get("tools").is_some(), shown);
        assert_eq!(body.get("tool_choice"), None);
    }
}

/// Google asks for this mark in place of a signature that is missing.
#[tokio::test]
async fn thk_04_gemini_is_told_when_a_signature_is_missing() {
    let first = with_tools("m");
    let (items, _) = talk(Service::Gemini, reply(Service::Gemini, true), first.clone()).await;
    let refusal = error("400 Bad Request", "", "broken signature");
    let (address, server) = serve_each(vec![refusal, reply(Service::Gemini, true)]).await;
    let provider = Provider::new(Service::Gemini, &address, None).unwrap();
    ask(&provider, after(&first, &items)).await;
    let body = body_of(&server.await.unwrap()[1]);
    let contents = body["contents"].as_array().unwrap();
    let parts = &contents[contents.len() - 2]["parts"];
    assert_eq!(
        parts[1]["thoughtSignature"],
        "skip_thought_signature_validator"
    );
    assert_eq!(parts[2].get("thoughtSignature"), None, "only the first one");
}

/// Some services leave the id out, or the number of the call. Every call still gets its own answer.
#[tokio::test]
async fn tool_01_calls_without_an_id_get_one() {
    let call = |more: Value| {
        let mut call = json!({ "function": { "name": "find", "arguments": { "q": "tea" } } });
        call.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        call
    };
    let calls = [
        call(json!({})),
        call(json!({ "index": 1 })),
        call(json!({ "index": 1, "id": "own" })),
    ];
    let reply = events(&[
        json!({ "choices": [{ "delta": { "tool_calls": calls }, "finish_reason": "stop" }] }),
    ]);
    let (items, _) = talk(Service::Other, reply, with_tools("m")).await;
    let calls = calls_of(&items);
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!(calls[2].id, "own");
    assert!(
        calls
            .iter()
            .all(|call| !call.id.is_empty() && call.input == json!({ "q": "tea" }))
    );
    assert_ne!(calls[0].id, calls[1].id);

    // Google finds the answer by its place then, and an id that it does not know would only confuse it.
    let part = json!({ "functionCall": { "name": "find" }, "thoughtSignature": "SIG" });
    let reply = events(&[
        json!({ "candidates": [{ "content": { "parts": [part] }, "finishReason": "STOP" }] }),
    ]);
    let first = with_tools("m");
    let (items, _) = talk(Service::Gemini, reply, first.clone()).await;
    assert!(!calls_of(&items)[0].id.is_empty());
    let (_, sent) = talk(Service::Gemini, ok(""), after(&first, &items)).await;
    let body = body_of(&sent);
    let last = body["contents"].as_array().unwrap().last().unwrap();
    assert_eq!(last["parts"][0]["functionResponse"].get("id"), None);
}

/// Small models write broken JSON now and then. The tool will say so, and the next request is still in order.
#[tokio::test]
async fn tool_01_broken_input_is_passed_on_as_text() {
    let first = with_tools("m");
    let (items, _) = talk(
        Service::Other,
        chat(r#"{"q": tea"#, "tool_calls"),
        first.clone(),
    )
    .await;
    assert_eq!(calls_of(&items)[0].input, json!(r#"{"q": tea"#));
    let (_, sent) = talk(Service::Other, ok(""), after(&first, &items)).await;
    let body = body_of(&sent);
    let arguments = &body["messages"][4]["tool_calls"][0]["function"]["arguments"];
    let arguments: Value = serde_json::from_str(arguments.as_str().unwrap()).unwrap();
    assert!(arguments.is_object(), "some services accept nothing else");
}

/// Postgres refuses this invisible character.
#[tokio::test]
async fn tool_01_a_null_character_is_taken_out_of_the_input() {
    let arguments = r#"{"q":"a\u0000b","list":["\u0000"]}"#;
    let reply = chat(arguments, "tool_calls").replace(r#""find""#, r#""fi\u0000nd""#);
    let reply = reply.replace(r#""c1""#, r#""c\u00001""#);
    let (items, _) = talk(Service::Other, reply, with_tools("m")).await;
    let expected = ToolCall {
        id: "c1".into(),
        name: "find".into(),
        input: json!({ "q": "ab", "list": [""] }),
    };
    assert_eq!(calls_of(&items)[0], expected);
}

#[tokio::test]
async fn tool_01_a_model_that_cannot_use_tools_is_recognised() {
    for (status, message) in [
        (
            "400 Bad Request",
            "registry.ollama.ai/library/gemma:2b does not support tools",
        ),
        ("404 Not Found", "No endpoints found that support tool use."),
        (
            "400 Bad Request",
            "\"auto\" tool choice requires --enable-auto-tool-choice to be set",
        ),
    ] {
        let refusal = || error(status, "", message);
        let (items, _) = talk(Service::Other, refusal(), with_tools("m")).await;
        assert_eq!(items, [Err(ProviderError::NoTools)], "{message}");
        let (items, _) = talk(Service::Other, refusal(), request("m")).await;
        assert_ne!(items, [Err(ProviderError::NoTools)], "{message}");
    }
    assert!(!ProviderError::NoTools.worth_retrying());
}

/// A service that does not know this field is asked without it. Calls are left out in any case.
#[tokio::test]
async fn tool_01_a_service_may_not_know_how_to_forbid_calls() {
    let refusal = error(
        "400 Bad Request",
        "",
        "this model does not support tool_choice",
    );
    let (address, server) = serve_each(vec![refusal, reply(Service::Other, true)]).await;
    let provider = Provider::new(Service::Other, &address, None).unwrap();
    let finish = ChatRequest {
        may_call: false,
        ..with_tools("m")
    };
    let items = ask(&provider, finish).await;
    assert_eq!(
        items.last(),
        Some(&Ok(StreamItem::Done(StopReason::Finished)))
    );
    assert_eq!(calls_of(&items), []);
    assert_eq!(body_of(&server.await.unwrap()[1]).get("tool_choice"), None);
}
