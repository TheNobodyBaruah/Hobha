//! The adapter against a tiny server inside the test. No real provider is ever called.
//!
//! `fixtures/nim_reasoning.txt` was written by hand from NVIDIA's description of its API.

mod common;

use std::time::Duration;

use common::{KEY, body_of, error, kept, ok, read_request, serve, text_of};
use futures::StreamExt;
use hobha_llm::*;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const REPLY: &str = include_str!("fixtures/nim_reasoning.txt");
/// What the adapter adds to a whole reply when the service does not say how long it was.
const NOT_COUNTED: Result<StreamItem, ProviderError> = Ok(StreamItem::Usage(Usage {
    input_tokens: 0,
    cached_input_tokens: 0,
    stored_input_tokens: 0,
    output_tokens: 0,
    cost_micros: None,
}));

fn request() -> ChatRequest {
    ChatRequest {
        model: "thinkingmachines/inkling-2-small".into(),
        messages: vec![
            ChatMessage::new(ChatRole::System, "You like tea."),
            ChatMessage::new(ChatRole::Assistant, "Hello."),
            ChatMessage::new(ChatRole::User, "Tea or coffee?"),
        ],
        thinking: Thinking::Usual,
        max_output_tokens: None,
        tools: Vec::new(),
        may_call: false,
    }
}

async fn ask(address: &str, request: ChatRequest) -> common::Items {
    let provider = Provider::new(Service::Other, address, Some(ApiKey::new(KEY))).unwrap();
    common::ask(&provider, request).await
}

async fn ask_for(response: String) -> common::Items {
    common::talk(Service::Other, response, request()).await.0
}

#[tokio::test]
async fn llm_02_a_reply_arrives_whole_however_it_is_cut() {
    for size in [1, 7, 100_000] {
        let (address, _server) = serve(ok(REPLY), size).await;
        let items: Vec<_> = ask(&address, request())
            .await
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let expected = [
            StreamItem::ThoughtDelta("The user likes ".into()),
            StreamItem::ThoughtDelta("tea.".into()),
            StreamItem::TextDelta("Tea 🍵 is ".into()),
            StreamItem::TextDelta("better, नमस्ते.".into()),
            StreamItem::Usage(Usage {
                input_tokens: 21,
                output_tokens: 34,
                ..Usage::default()
            }),
            StreamItem::Done(StopReason::Finished),
        ];
        assert_eq!(items, expected);
    }
}

#[tokio::test]
async fn thk_03_thoughts_are_never_part_of_the_text() {
    let items = ask_for(ok(REPLY)).await;
    assert_eq!(text_of(&items), "Tea 🍵 is better, नमस्ते.");
}

#[tokio::test]
async fn llm_02_the_request_has_the_right_shape() {
    let (address, server) = serve(ok(REPLY), 4096).await;
    ask(&address, request()).await;
    let sent = server.await.unwrap();
    let (head, body) = sent.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("POST /v1/chat/completions "), "{head}");
    let bearer = format!("authorization: bearer {KEY}");
    assert!(head.to_lowercase().contains(&bearer));

    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    let expected = serde_json::json!({
        "model": "thinkingmachines/inkling-2-small",
        "messages": [
            { "role": "system", "content": "You like tea." },
            { "role": "assistant", "content": "Hello." },
            { "role": "user", "content": "Tea or coffee?" },
        ],
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    assert_eq!(body, expected); // THK-07: and no thinking setting
}

#[tokio::test]
async fn llm_02_the_longest_reply_is_sent_when_asked_for() {
    let (address, server) = serve(ok(REPLY), 4096).await;
    let request = ChatRequest {
        max_output_tokens: Some(500),
        ..request()
    };
    ask(&address, request).await;
    assert!(server.await.unwrap().contains(r#""max_tokens":500"#));
}

/// It was reached, so the user should not go looking for a wrong address or a broken network.
#[tokio::test]
async fn run_10_a_model_that_stays_silent_is_not_called_unreachable() {
    let limit = Duration::from_millis(200);
    // One never answers. The other accepts the request, and then says nothing more.
    for start in [
        "",
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n",
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut connection, _) = listener.accept().await.unwrap();
            read_request(&mut connection).await;
            connection.write_all(start.as_bytes()).await.unwrap();
            std::future::pending::<()>().await;
        });
        let provider = Provider::with_silence_limit(Service::Other, &address, None, limit).unwrap();
        let reply = provider.stream(request()).collect();
        let items: common::Items = tokio::time::timeout(Duration::from_secs(10), reply)
            .await
            .expect("no hanging");
        server.abort();
        assert_eq!(items, [Err(ProviderError::Silent(limit))]);
        assert!(ProviderError::Silent(limit).worth_retrying());
        let text = ProviderError::Silent(limit).to_string();
        assert!(
            !text.contains("reached") && text.contains("another model"),
            "{text}"
        );
    }
}

#[tokio::test]
async fn run_10_a_provider_that_is_not_there_is_unavailable() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    drop(listener);
    let items = ask(&address, request()).await;
    assert!(matches!(items[..], [Err(ProviderError::Unavailable(_))]));
}

/// Otherwise half a sentence would look like a finished one.
#[tokio::test]
async fn run_10_a_reply_that_breaks_off_is_an_error() {
    let (half, _) = REPLY.split_once("better").unwrap();
    let items = ask_for(ok(half)).await;
    assert_eq!(text_of(&items), "Tea 🍵 is ");
    assert!(matches!(items.last(), Some(Err(ProviderError::Broken(_)))));
}

#[tokio::test]
async fn run_10_an_error_in_the_middle_of_a_reply_is_reported() {
    let body = "data: {\"error\":{\"message\":\"out of memory\"}}\n\n";
    let items = ask_for(ok(body)).await;
    let expected = ProviderError::Broken("out of memory".into());
    assert_eq!(items, [Err(expected)]);
}

#[tokio::test]
async fn llm_02_the_reason_for_stopping_is_kept() {
    for (sent, expected) in [
        ("stop", StopReason::Finished),
        ("length", StopReason::TooLong),
        ("content_filter", StopReason::Filtered),
        ("tired", StopReason::Other("tired".into())),
    ] {
        // Some providers leave out the final [DONE].
        let body = format!(
            "data: {{\"choices\":[{{\"index\":0,\"delta\":{{}},\"finish_reason\":\"{sent}\"}}]}}\n\n"
        );
        let expected = [NOT_COUNTED, Ok(StreamItem::Done(expected))];
        assert_eq!(ask_for(ok(&body)).await, expected);
    }
}

/// Postgres refuses this character, so one would stop a conversation from being saved.
#[tokio::test]
async fn hist_01_null_characters_are_removed() {
    let body = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"a\\u0000b\",\"reasoning_content\":\"\\u0000\"},\"finish_reason\":\"stop\"}]}\n\n";
    let items = ask_for(ok(body)).await;
    let done = Ok(StreamItem::Done(StopReason::Finished));
    let text = Ok(StreamItem::TextDelta("ab".into()));
    assert_eq!(items, [text, NOT_COUNTED, done]);
}

/// Stop must end the request, not only stop listening to it.
#[tokio::test]
async fn run_06_dropping_the_reply_cancels_the_request() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        read_request(&mut connection).await;
        let (start, _) = REPLY.split_once("data: [DONE]").unwrap();
        connection.write_all(ok(start).as_bytes()).await.unwrap();
        let mut more = [0; 16];
        connection.read(&mut more).await // waits until the other side hangs up
    });
    let provider = Provider::new(Service::Other, &address, None).unwrap();
    let mut reply = provider.stream(request());
    assert!(reply.next().await.unwrap().is_ok());
    drop(reply);
    let hung_up = tokio::time::timeout(Duration::from_secs(2), server).await;
    let read = hung_up.expect("within 2 seconds").unwrap();
    assert!(matches!(read, Ok(0) | Err(_)));
}

/// Many providers show the whole address in their examples, so people paste all of it.
#[test]
fn llm_01_the_end_of_a_pasted_address_is_left_out() {
    let base = "https://example.com/v1";
    for pasted in [
        base,
        "https://example.com/v1/",
        "https://example.com/v1/chat/completions",
        " https://example.com/v1/chat/completions/ ",
    ] {
        assert_eq!(base_address(pasted), base);
    }
}

#[tokio::test]
async fn llm_01_a_whole_pasted_address_works() {
    let (address, server) = serve(ok(""), 1000).await;
    ask(&format!("{address}/chat/completions"), request()).await;
    let sent = server.await.unwrap();
    assert_eq!(sent.matches("/chat/completions").count(), 1, "{sent}");
}

#[tokio::test]
async fn llm_01_a_404_says_where_to_look() {
    let items = ask_for(error("404 Not Found", "", "404 page not found")).await;
    let [Err(problem)] = &items[..] else {
        panic!("{items:?}");
    };
    assert!(!problem.worth_retrying());
    let text = problem.to_string();
    assert!(text.contains("model") && text.contains("address"), "{text}");
}

/// Ollama and OpenRouter call it `reasoning`. If both names are there, they mean the same thoughts.
#[tokio::test]
async fn thk_01_thoughts_are_found_under_either_name() {
    for delta in [
        r#"{"reasoning":"Hmm."}"#,
        r#"{"reasoning_content":"Hmm."}"#,
        r#"{"reasoning":"Hmm.","reasoning_content":"Hmm."}"#,
        r#"{"reasoning":"Hmm.","reasoning_content":""}"#,
        r#"{"reasoning":"Hmm.","reasoning_content":null}"#,
    ] {
        let body = format!(
            "data: {{\"choices\":[{{\"delta\":{delta}}}]}}\n\n\
             data: {{\"choices\":[{{\"delta\":{{\"content\":\"Tea\"}},\"finish_reason\":\"stop\"}}]}}\n\n"
        );
        let expected = [
            Ok(StreamItem::ThoughtDelta("Hmm.".into())),
            Ok(StreamItem::TextDelta("Tea".into())),
            NOT_COUNTED,
            Ok(StreamItem::Done(StopReason::Finished)),
        ];
        assert_eq!(ask_for(ok(&body)).await, expected, "{delta}");
    }
}

/// OpenRouter passes on what other companies show, and some of them show only summaries.
#[tokio::test]
async fn thk_01_openrouter_summaries_are_not_called_raw() {
    let body = |kind: &str| {
        let details = json!([{ "type": kind, "text": "Hmm." }]);
        let delta = json!({ "reasoning": "Hmm.", "reasoning_details": details });
        let thinks = json!({ "choices": [{ "delta": delta }] });
        let answers =
            json!({ "choices": [{ "delta": { "content": "Tea" }, "finish_reason": "stop" }] });
        ok(&format!("data: {thinks}\n\ndata: {answers}\n\n"))
    };
    for (model, kind, summary) in [
        ("deepseek/some-model", "reasoning.text", false),
        ("openai/some-model", "reasoning.summary", true),
        // These companies never show the thinking itself, whatever it is called here.
        ("anthropic/claude-x", "reasoning.text", true),
        ("~anthropic/claude-latest", "reasoning.text", true),
        ("google/gemini-x", "reasoning.text", true),
        ("google/gemma-x", "reasoning.text", false),
    ] {
        let request = common::request(model);
        let (items, _) = common::talk(Service::OpenRouter, body(kind), request).await;
        let expected = if summary {
            StreamItem::SummaryDelta("Hmm.".into())
        } else {
            StreamItem::ThoughtDelta("Hmm.".into())
        };
        assert_eq!(items[0], Ok(expected), "{model}");
    }
}

/// Each of these wants its thinking back in another field, and the rest do not want it at all. DeepSeek
/// ignores it as long as there are no tools, so it is only kept (the owner's decision).
#[tokio::test]
async fn thk_04_each_service_gets_its_thinking_back_as_it_was() {
    let body = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"H\",\"reasoning_details\":[{\"id\":1}]}}]}\n\n\
        data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"m\",\"reasoning_details\":[{\"id\":2}]}}]}\n\n\
        data: {\"choices\":[{\"delta\":{\"content\":\"Tea\"},\"finish_reason\":\"stop\"}]}\n\n";
    let thought = json!({ "role": "assistant", "content": "Tea", "reasoning_content": "Hm" });
    let details = json!({ "role": "assistant", "content": "Tea", "reasoning_details": [{ "id": 1 }, { "id": 2 }] });
    let plain = json!({ "role": "assistant", "content": "Good morning." });
    for (service, expected) in [
        (Service::DeepSeek, Some(&plain)),
        (Service::MiniMax, Some(&thought)),
        (Service::OpenRouter, Some(&details)),
        (Service::Nvidia, None),
        (Service::Ollama, None),
        (Service::Other, None),
    ] {
        let (items, _) = common::talk(service, ok(body), common::request("m")).await;
        let data = kept(&items);
        assert_eq!(data.is_some(), expected.is_some(), "{service:?}");
        if let (Some(data), Some(expected)) = (data, expected) {
            let again = common::request_with("m", data);
            let (_, sent) = common::talk(service, ok(body), again).await;
            assert_eq!(&body_of(&sent)["messages"][2], expected, "{service:?}");
        }
    }
}
