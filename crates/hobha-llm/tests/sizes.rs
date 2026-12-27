//! How much a model can hold, and what happens when it is too much (CTX-04, CTX-06).

mod common;

use common::*;
use hobha_llm::*;
use serde_json::{Value, json};

fn answer(body: &Value) -> String {
    let body = body.to_string();
    format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn loaded(name: &str, size: u64) -> String {
    answer(&json!({ "models": [
        { "name": "another:1b", "context_length": 99 },
        { "name": name, "context_length": size },
    ] }))
}

#[tokio::test]
async fn ctx_04_known_models_are_in_a_list_and_others_count_as_small() {
    let far = "https://example.com/v1";
    for (service, address, model, expected) in [
        (
            Service::Anthropic,
            far,
            "claude-opus-5-6",
            Window::known(1_000_000),
        ),
        (
            Service::OpenAi,
            far,
            "gpt-4o-2024-11-20",
            Window::known(128_000),
        ),
        (
            Service::OpenRouter,
            far,
            "openai/gpt-5:free",
            Window::known(400_000),
        ),
        (Service::OpenAi, far, "gpt-99", Window::UNKNOWN),
        (Service::Other, far, "any", Window::UNKNOWN),
        (
            Service::Other,
            "http://127.0.0.1:1/v1",
            "any",
            Window::ON_THIS_COMPUTER,
        ),
        (
            Service::Ollama,
            "http://127.0.0.1:1/v1",
            "gemma4:cloud",
            Window::UNKNOWN,
        ),
    ] {
        let provider = Provider::new(service, address, None).unwrap();
        assert_eq!(provider.window(model).await, expected, "{model}");
    }
}

/// Measured with Ollama 0.40: about a model it says 131,072, and then loads it with 4,096.
#[tokio::test]
async fn ctx_04_ollama_is_asked_what_a_loaded_model_holds() {
    for (model, name) in [
        ("tea:4b", "tea:4b"),
        ("tea", "tea:latest"),
        ("Tea", "tea:latest"),
    ] {
        let (address, server) = serve_each(vec![loaded(name, 4_096)]).await;
        let provider = Provider::new(Service::Ollama, &address, None).unwrap();
        assert_eq!(provider.window(model).await, Window::known(4_096));
        assert!(server.await.unwrap()[0].starts_with("GET /api/ps HTTP/1.1"));
    }
}

#[tokio::test]
async fn ctx_04_ollama_loads_a_model_to_find_out() {
    let nothing = answer(&json!({ "models": [] }));
    let done = answer(&json!({ "done": true }));
    let (address, server) = serve_each(vec![nothing, done, loaded("tea:4b", 32_768)]).await;
    let provider = Provider::new(Service::Ollama, &address, None).unwrap();
    assert_eq!(provider.window("tea:4b").await, Window::known(32_768));
    let sent = server.await.unwrap();
    assert!(sent[1].starts_with("POST /api/generate HTTP/1.1"));
    assert_eq!(body_of(&sent[1]), json!({ "model": "tea:4b" }));

    // Nobody is there. The turn itself will say so.
    let provider = Provider::new(Service::Ollama, "http://127.0.0.1:1/v1", None).unwrap();
    assert_eq!(provider.window("tea:4b").await, Window::ON_THIS_COMPUTER);
}

#[tokio::test]
async fn ctx_04_a_request_that_is_too_long_is_told_from_other_mistakes() {
    for (service, status, message) in [
        (
            Service::OpenAi,
            "400 Bad Request",
            json!({ "code": "context_length_exceeded", "message": "Too much" }),
        ),
        (
            Service::Anthropic,
            "400 Bad Request",
            json!({ "type": "invalid_request_error", "message": "prompt is too long: 210000 tokens > 200000 maximum" }),
        ),
        (
            Service::Gemini,
            "400 Bad Request",
            json!({ "message": "The input token count (1200000) exceeds the maximum number of tokens allowed (1048576)." }),
        ),
        (
            Service::Nvidia,
            "400 Bad Request",
            json!({ "message": "This model's maximum context length is 64000 tokens." }),
        ),
    ] {
        let response = error(status, "", &json!({ "error": message }).to_string());
        let (items, _) = talk(service, response, request("m")).await;
        assert!(
            matches!(&items[..], [Err(why @ ProviderError::TooLong(_))] if !why.worth_retrying()),
            "{service:?}: {items:?}"
        );
    }
    let response = error(
        "400 Bad Request",
        "",
        r#"{"error":{"message":"unknown field"}}"#,
    );
    let (items, _) = talk(Service::OpenAi, response, request("m")).await;
    assert!(matches!(&items[..], [Err(ProviderError::Refused { .. })]));
}

/// Claude keeps what comes before the mark, and that costs extra. So what changes comes after it.
#[tokio::test]
async fn ctx_06_the_part_that_changes_comes_after_what_claude_keeps() {
    let mut asked = request("claude-opus-5-6");
    asked.messages[1].apart = Some("Your turn.".into());
    asked.messages[3].apart = Some("Places. Your turn.".into());
    let (_, sent) = talk(Service::Anthropic, ok(""), asked.clone()).await;
    let body = body_of(&sent);
    assert_eq!(body.get("cache_control"), None);
    assert_eq!(
        body["messages"],
        json!([
            { "role": "user", "content": [
                { "type": "text", "text": "Hello." },
                { "type": "text", "text": "Your turn." },
            ] },
            { "role": "assistant", "content": "Good morning." },
            { "role": "user", "content": [
                { "type": "text", "text": "Tea or coffee?", "cache_control": { "type": "ephemeral" } },
                { "type": "text", "text": "Places. Your turn." },
            ] },
        ])
    );

    // Nothing is new, so the mark is on the message before.
    asked.messages[3].text.clear();
    let (_, sent) = talk(Service::Anthropic, ok(""), asked).await;
    let messages = &body_of(&sent)["messages"];
    assert_eq!(
        messages[1]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );
    assert_eq!(
        messages[2]["content"],
        json!([{ "type": "text", "text": "Places. Your turn." }])
    );
}

#[tokio::test]
async fn ctx_06_the_other_services_get_both_parts_as_one_text() {
    for service in [Service::OpenAi, Service::Gemini, Service::Nvidia] {
        let mut asked = request("m");
        asked.messages[3].apart = Some("Places.".into());
        let (_, sent) = talk(service, ok(""), asked).await;
        assert!(sent.contains(r"Tea or coffee?\n\nPlaces."), "{sent}");
    }
}
