//! What a reply costs, and accounts without credit (UI-03, RUN-09, RUN-10).

mod common;

use std::time::Duration;

use common::*;
use hobha_llm::*;
use serde_json::{Value, json};

fn event(event: &Value) -> String {
    ok(&format!("data: {event}\n\n"))
}

async fn usage_of(service: Service, model: &str, response: String) -> Usage {
    let (items, _) = talk(service, response, request(model)).await;
    let usage = items.iter().find_map(|item| match item {
        Ok(StreamItem::Usage(usage)) => Some(*usage),
        _ => None,
    });
    usage.unwrap_or_else(|| panic!("{service:?}: {items:?}"))
}

fn openai(usage: Value) -> String {
    event(&json!({ "type": "response.completed", "response": { "usage": usage } }))
}

fn anthropic(usage: Value) -> String {
    let start = json!({ "type": "message_start", "message": { "usage": usage } });
    let end = json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" },
        "usage": { "output_tokens": 1000 } });
    ok(&format!("data: {start}\n\ndata: {end}\n\n"))
}

fn gemini(usage: Value) -> String {
    event(&json!({ "candidates": [{ "finishReason": "STOP" }], "usageMetadata": usage }))
}

fn chat(usage: Value) -> String {
    event(
        &json!({ "choices": [{ "delta": { "content": "Tea" }, "finish_reason": "stop" }], "usage": usage }),
    )
}

/// The services count in different ways. Hobha means the same by each number, whoever sent it.
#[tokio::test]
async fn run_09_input_that_was_reused_or_stored_is_counted_apart() {
    let details = json!({ "cached_tokens": 6000, "cache_write_tokens": 3000 });
    for (service, model, response, stored, cost_micros) in [
        (
            // 1000 × 2.00 + 6000 × 0.10 + 3000 × 2.50 + 1000 × 10.00, in millionths of a dollar
            Service::OpenAi,
            "gpt-6.2-sol",
            openai(
                json!({ "input_tokens": 10_000, "input_tokens_details": details, "output_tokens": 1000 }),
            ),
            3000,
            20_100,
        ),
        (
            // Here `input_tokens` is only the rest.
            Service::Anthropic,
            "claude-sonnet-5-6",
            anthropic(
                json!({ "input_tokens": 1000, "cache_read_input_tokens": 6000,
                "cache_creation_input_tokens": 3000, "output_tokens": 1 }),
            ),
            3000,
            20_100,
        ),
        (
            // 4000 × 0.30 + 6000 × 0.03 + 1000 × 2.50
            Service::Gemini,
            "models/gemini-3.5-flash-lite",
            gemini(
                json!({ "promptTokenCount": 10_000, "cachedContentTokenCount": 6000,
                "candidatesTokenCount": 400, "thoughtsTokenCount": 600 }),
            ),
            0,
            3880,
        ),
        (
            // 4000 × 0.30 + 6000 × 0.006 + 1000 × 1.20
            Service::DeepSeek,
            "deepseek-flash",
            chat(json!({ "prompt_tokens": 10_000, "completion_tokens": 1000,
                "prompt_tokens_details": { "cached_tokens": 6000 } })),
            0,
            2436,
        ),
    ] {
        let expected = Usage {
            input_tokens: 10_000,
            cached_input_tokens: 6000,
            stored_input_tokens: stored,
            output_tokens: 1000,
            cost_micros: Some(cost_micros),
        };
        assert_eq!(usage_of(service, model, response).await, expected);
    }
}

#[tokio::test]
async fn run_09_a_very_long_prompt_has_its_own_price() {
    let usage =
        |input: u64| anthropic(json!({ "input_tokens": 0, "cache_read_input_tokens": input }));
    // A date at the end of the name does not make it another model.
    let model = "claude-haiku-5-5-20261001";
    for (input, cost) in [(100_000, 1000 + 500), (100_001, 5000 + 2500)] {
        let usage = usage_of(Service::Anthropic, model, usage(input)).await;
        assert_eq!(usage.cost_micros, Some(cost), "{input}");
    }
}

#[tokio::test]
async fn ui_03_only_what_is_certain_is_called_free() {
    let usage = || chat(json!({ "prompt_tokens": 1000, "completion_tokens": 1000 }));
    for (service, model, cost) in [
        (Service::Nvidia, "any/model", Some(0)),
        (Service::Ollama, "llama3.2:3b", Some(0)),
        // These run in Ollama's cloud, and can cost money.
        (Service::Ollama, "gpt-oss:120b-cloud", None),
        (Service::Ollama, "kimi-k3:cloud", None),
        (Service::Other, "any-model", None),
        (Service::DeepSeek, "deepseek-v9", None),
        (Service::OpenRouter, "any/model", None),
    ] {
        let usage = usage_of(service, model, usage()).await;
        assert_eq!(usage.cost_micros, cost, "{service:?} {model}");
    }
}

#[tokio::test]
async fn ui_03_openrouter_says_itself_what_a_reply_cost() {
    let usage = |more: Value| {
        let mut usage = json!({ "prompt_tokens": 1000, "completion_tokens": 1000 });
        usage
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        chat(usage)
    };
    for (more, cost) in [
        (json!({ "cost": 0.00123 }), Some(1230)),
        (json!({ "cost": 0 }), Some(0)),
        (json!({ "cost": null }), None),
        (json!({ "cost": -1 }), None),
        // With the user's own key at another service, `cost` is only OpenRouter's fee.
        (
            json!({ "cost": 0.0001, "is_byok": true, "cost_details": { "upstream_inference_cost": 0.002 } }),
            Some(2100),
        ),
        (json!({ "cost": 0.0001, "is_byok": true }), None),
    ] {
        let response = usage(more.clone());
        assert_eq!(
            usage_of(Service::OpenRouter, "a/b", response)
                .await
                .cost_micros,
            cost,
            "{more}"
        );
        // Hobha does not know what any other service would mean by it.
        let response = usage(more);
        assert_eq!(
            usage_of(Service::Other, "a/b", response).await.cost_micros,
            None
        );
    }
}

/// Otherwise a cost limit would go on without noticing that a reply is missing.
#[tokio::test]
async fn run_09_a_reply_without_a_count_has_an_unknown_cost() {
    let nothing = || event(&json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] }));
    let start = json!({ "type": "message_start", "message": {} });
    let end = json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } });
    let claude = ok(&format!("data: {start}\n\ndata: {end}\n\n"));
    let google = event(&json!({ "candidates": [{ "finishReason": "STOP" }] }));
    let gemini_model = "gemini-3.5-flash-lite";
    for (service, model, response, cost) in [
        (Service::DeepSeek, "deepseek-flash", nothing(), None),
        (Service::DeepSeek, "deepseek-flash", chat(json!({})), None),
        (Service::OpenRouter, "any/model", nothing(), None),
        (Service::OpenAi, "gpt-6.2-sol", openai(json!(null)), None),
        (Service::Anthropic, "claude-sonnet-5-6", claude, None),
        (Service::Gemini, gemini_model, google, None),
        (Service::Gemini, gemini_model, gemini(json!({})), None),
        // What is free is free, however long it was.
        (Service::Nvidia, "any/model", nothing(), Some(0)),
        (Service::Ollama, "llama3.2:3b", chat(json!({})), Some(0)),
    ] {
        let usage = usage_of(service, model, response).await;
        assert_eq!(usage.cost_micros, cost, "{service:?} {model}");
    }
}

/// Any service can add fields of its own under the same names. That must not spoil the reply.
#[tokio::test]
async fn llm_02_strange_numbers_do_not_spoil_a_reply() {
    for strange in [
        json!({ "cost": { "total_cost": 0.1 }, "is_byok": null, "cost_details": 7 }),
        json!({ "cost": "0.1", "prompt_tokens_details": "none" }),
        json!({ "prompt_tokens_details": { "cached_tokens": null, "cache_write_tokens": -1 } }),
    ] {
        for service in [Service::Other, Service::OpenRouter] {
            let mut usage = strange.clone();
            usage["prompt_tokens"] = json!(1000);
            let usage = usage_of(service, "a/b", chat(usage)).await;
            let expected = Usage {
                input_tokens: 1000,
                ..Usage::default()
            };
            assert_eq!(usage, expected, "{strange}");
        }
    }
}

/// A cost limit asks this before it promises anything.
#[test]
fn run_09_it_is_known_beforehand_whether_there_is_a_price() {
    let known = |service: Service, model: &str| {
        let provider = Provider::new(service, "http://localhost:1/v1", None).unwrap();
        provider.price_is_known(model)
    };
    assert!(known(Service::OpenAi, "gpt-6-luna"));
    assert!(known(Service::OpenRouter, "any/model"));
    assert!(known(Service::Nvidia, "any/model"));
    assert!(!known(Service::OpenAi, "gpt-6-luna-pro"));
    assert!(!known(Service::Other, "gpt-6-luna"));
}

fn refusals() -> Vec<(Service, &'static str, Value)> {
    vec![
        (
            Service::OpenAi,
            "429 Too Many Requests",
            json!({ "code": "credit_balance_exhausted" }),
        ),
        (
            Service::OpenAi,
            "429 Too Many Requests",
            json!({ "type": "insufficient_quota", "code": "new" }),
        ),
        (
            Service::OpenAi,
            "429 Too Many Requests",
            json!({ "code": "project_spend_limit_exceeded" }),
        ),
        (
            Service::OpenAi,
            "429 Too Many Requests",
            json!({ "code": "organization_usage_limit_exceeded" }),
        ),
        (
            Service::Anthropic,
            "402 Payment Required",
            json!({ "type": "billing_error" }),
        ),
        (
            Service::Anthropic,
            "429 Too Many Requests",
            json!({ "type": "rate_limit_error", "details": { "error_code": "enforced_spend_limit_reached" } }),
        ),
        (
            Service::DeepSeek,
            "402 Payment Required",
            json!({ "code": "invalid_request_error" }),
        ),
        (
            Service::OpenRouter,
            "402 Payment Required",
            json!({ "code": 402 }),
        ),
    ]
}

#[tokio::test]
async fn run_10_an_account_without_credit_is_not_asked_again() {
    for (service, status, mut why) in refusals() {
        why["message"] = json!(format!("Add credits for {KEY}."));
        let body = json!({ "error": why }).to_string();
        let (items, _) = talk(
            service,
            error(status, "retry-after: 1\r\n", &body),
            request("m"),
        )
        .await;
        let [Err(problem)] = &items[..] else {
            panic!("{items:?}");
        };
        assert!(
            matches!(problem, ProviderError::NoCredit(_)),
            "{why}: {problem:?}"
        );
        assert!(!problem.worth_retrying());
        let text = problem.to_string();
        assert!(
            text.contains("Add credits") && !text.contains('{'),
            "{text}"
        );
        assert!(!text.contains(KEY), "SEC-01: {text}");
    }
}

/// The same can come after the reply has begun.
#[tokio::test]
async fn run_10_no_credit_is_also_understood_in_the_middle_of_a_reply() {
    let failed = json!({ "type": "response.failed",
        "response": { "error": { "code": "credit_balance_exhausted", "message": "Empty." } } });
    let spent = json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "Empty.",
        "details": { "error_code": "enforced_spend_limit_reached" } } });
    let chat = json!({ "error": { "code": 402, "message": "Empty." } });
    let minimax =
        json!({ "choices": null, "base_resp": { "status_code": 1008, "status_msg": "Empty." } });
    for (service, sent) in [
        (Service::OpenAi, failed),
        (Service::Anthropic, spent),
        (Service::OpenRouter, chat),
        (Service::MiniMax, minimax),
    ] {
        let (items, _) = talk(service, event(&sent), request("m")).await;
        assert_eq!(
            items,
            [Err(ProviderError::NoCredit("Empty.".into()))],
            "{service:?}"
        );
    }
}

#[tokio::test]
async fn run_10_a_real_rate_limit_is_still_one() {
    let limited = |retry_after| [Err(ProviderError::RateLimited { retry_after })];
    let seconds = |seconds| Some(Duration::from_millis(seconds));
    let status = "429 Too Many Requests";
    let openai =
        json!({ "error": { "type": "rate_limit_error", "code": "slow_down" } }).to_string();
    // Google says it in the answer itself.
    let google = |delay: &str| {
        let info =
            json!({ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay });
        json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "details": [{}, info] } })
            .to_string()
    };
    for (service, header, body, wait) in [
        (Service::OpenAi, "retry-after: 7\r\n", openai, seconds(7000)),
        (Service::Other, "", "slow down".to_owned(), None),
        (Service::Gemini, "", google("34.5s"), seconds(34_500)),
        (Service::Gemini, "", google("soon"), None),
        (Service::Gemini, "", google("-1s"), None),
    ] {
        let (items, _) = talk(service, error(status, header, &body), request("m")).await;
        assert_eq!(items, limited(wait), "{service:?} {body}");
    }
    // Whatever arrives, it must not stop the program.
    for body in ["[{\"error\":{}}]", "\"no\"", "7", "{\"error\":\"no\"}", ""] {
        let (items, _) = talk(Service::Gemini, error(status, "", body), request("m")).await;
        assert_eq!(items, limited(None), "{body}");
    }
    let minimax = json!({ "base_resp": { "status_code": 1002, "status_msg": "rate limit" } });
    let (items, _) = talk(Service::MiniMax, event(&minimax), request("m")).await;
    assert_eq!(items, limited(None));
}

/// Claude reuses its work only when it is asked to. OpenRouter and the others are not told anything new.
#[tokio::test]
async fn run_09_claude_is_asked_to_reuse_the_conversation_so_far() {
    for service in Service::ALL {
        let (_, sent) = talk(service, ok(""), request("claude-x")).await;
        let expected = match service {
            Service::Anthropic => json!({ "type": "ephemeral" }),
            _ => Value::Null,
        };
        assert_eq!(body_of(&sent)["cache_control"], expected, "{service:?}");
    }
}
