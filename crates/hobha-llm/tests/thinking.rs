//! Which thinking setting each model is sent. The expected values come from the documentation of each
//! service, and not from `model_capabilities.toml`, so that a mistake there is noticed.

mod common;

use std::time::Duration;

use Thinking::{High, Low, Medium, Off, Usual};
use common::{KEY, ask, body_of, error, ok, request, serve_each, talk, text_of};
use hobha_llm::*;
use serde_json::{Value, json};

/// Every field with which one of the services is told how to think.
const FIELDS: [&str; 7] = [
    "chat_template_kwargs",
    "generationConfig",
    "output_config",
    "reasoning",
    "reasoning_effort",
    "reasoning_split",
    "thinking",
];

/// Only the part of the request that is about thinking.
async fn sent(service: Service, model: &str, thinking: Thinking) -> Value {
    let request = ChatRequest {
        thinking,
        ..request(model)
    };
    let (_, sent) = talk(service, ok("data: {}\n\n"), request).await;
    let mut body = body_of(&sent);
    let body = body.as_object_mut().unwrap();
    body.retain(|name, _| FIELDS.contains(&name.as_str()));
    json!(body)
}

#[tokio::test]
async fn thk_06_each_model_gets_only_settings_it_accepts() {
    let summary = json!({ "type": "adaptive", "display": "summarized" });
    let claude =
        |effort: &str| json!({ "thinking": summary, "output_config": { "effort": effort } });
    let claude_usual = json!({ "thinking": summary });
    let claude_off = |kind: &str| json!({ "thinking": { "type": kind } });
    let gpt = |effort: &str| json!({ "reasoning": { "effort": effort, "summary": "auto" } });
    let gpt_off = json!({ "reasoning": { "effort": "none" } });
    let gemini = |level: &str| {
        let thinking = json!({ "includeThoughts": true, "thinkingLevel": level });
        json!({ "generationConfig": { "thinkingConfig": thinking } })
    };
    let effort = |effort: &str| json!({ "reasoning_effort": effort });
    let router = |effort: &str| json!({ "reasoning": { "effort": effort } });
    let disabled = json!({ "thinking": { "type": "disabled" } });
    let template = json!({ "chat_template_kwargs": { "enable_thinking": false } });
    let nothing = json!({});

    use Service::*;
    for (service, model, thinking, expected) in [
        // It always thinks, and refuses `disabled`.
        (Anthropic, "claude-opus-5-6", Usual, claude_usual.clone()),
        (Anthropic, "claude-opus-5-6", Off, claude("low")),
        (Anthropic, "claude-opus-5-6", High, claude("high")),
        (Anthropic, "claude-fable-5-2", Off, claude("low")),
        // `display` together with `disabled` is an error.
        (Anthropic, "claude-haiku-5-5", Off, claude_off("disabled")),
        (Anthropic, "claude-opus-5", Off, claude_off("disabled")),
        (
            Anthropic,
            "claude-sonnet-5-5",
            Off,
            claude_off("between_tools"),
        ),
        // It thinks only when asked, so asking for a summary would change what it does.
        (Anthropic, "claude-opus-4-8", Usual, nothing.clone()),
        (Anthropic, "claude-opus-4-8", Medium, claude("medium")),
        (Anthropic, "claude-opus-4-8", Off, claude_off("disabled")),
        // `adaptive` is an error here.
        (
            Anthropic,
            "claude-haiku-4-5-20251001",
            Usual,
            nothing.clone(),
        ),
        (
            Anthropic,
            "claude-haiku-4-5-20251001",
            High,
            nothing.clone(),
        ),
        (Anthropic, "claude-haiku-4-5", Off, claude_off("disabled")),
        (
            OpenAi,
            "gpt-6.3-astra",
            Usual,
            json!({ "reasoning": { "summary": "auto" } }),
        ),
        (OpenAi, "gpt-6.3-astra", Off, gpt("low")),
        (OpenAi, "gpt-6-astra", Off, gpt("low")),
        (OpenAi, "gpt-6-sol", Off, gpt_off.clone()),
        (OpenAi, "gpt-5.5-2026-04-23", Off, gpt_off.clone()),
        (OpenAi, "gpt-5.5", Low, gpt("low")),
        // Without a setting it does not think.
        (OpenAi, "gpt-5.1", Usual, nothing.clone()),
        (OpenAi, "gpt-5.1", Off, gpt_off),
        (OpenAi, "gpt-5.1", High, gpt("high")),
        // The oldest one refuses `none`, although its name begins like the others.
        (OpenAi, "gpt-5", Off, gpt("minimal")),
        (OpenAi, "gpt-4.1", Off, nothing.clone()),
        (Gemini, "gemini-helium", Off, gemini("minimal")),
        (Gemini, "models/gemini-4-carbon", Off, gemini("low")),
        (Gemini, "gemini-4-neon", High, gemini("high")),
        (
            Gemini,
            "gemini-4-neon",
            Usual,
            json!({ "generationConfig": { "thinkingConfig": { "includeThoughts": true } } }),
        ),
        (Gemini, "gemini-3-pro-preview", Low, gemini("low")),
        (
            Gemini,
            "gemini-3-pro-preview",
            Medium, // it has none
            json!({ "generationConfig": { "thinkingConfig": { "includeThoughts": true } } }),
        ),
        (DeepSeek, "deepseek-flash", Off, disabled.clone()),
        (DeepSeek, "deepseek-flash", Low, effort("low")),
        (DeepSeek, "deepseek-flash", Usual, nothing.clone()),
        (MiniMax, "MiniMax-M4", Off, effort("low")),
        (MiniMax, "MiniMax-M3", Off, disabled),
        (MiniMax, "MiniMax-M3", High, nothing.clone()),
        (OpenRouter, "anthropic/claude-opus-5.6", Off, router("low")),
        (OpenRouter, "openai/gpt-6-sol", Off, router("none")),
        (
            OpenRouter,
            "deepseek/deepseek-v4.1-flash:free",
            High,
            router("high"),
        ),
        // It always thinks, and has no level `medium`.
        (OpenRouter, "z-ai/glm-5.3:free", Off, router("low")),
        (OpenRouter, "z-ai/glm-5.3:free", Medium, nothing.clone()),
        (OpenRouter, "z-ai/glm-5.3:free", High, router("high")),
        (
            Nvidia,
            "nvidia/nemotron-3.5-lightning-30b-a3b",
            Off,
            template,
        ),
        (
            Nvidia,
            "nvidia/nemotron-3.5-lightning-30b-a3b",
            High,
            nothing.clone(),
        ),
        (
            Nvidia,
            "nvidia/nemotron-3-ultra-550b-a55b",
            Off,
            effort("none"),
        ),
        // Both went on thinking when they were sent `none`.
        (
            Nvidia,
            "thinkingmachines/inkling-2-mini",
            Off,
            effort("minimal"),
        ),
        (
            Nvidia,
            "thinkingmachines/inkling-2-small",
            Off,
            effort("minimal"),
        ),
        (Nvidia, "stepfun-ai/step-5-preview", Off, nothing),
    ] {
        let given = sent(service, model, thinking).await;
        assert_eq!(given, expected, "{service:?} {model} {thinking:?}");
    }
}

/// The names look like models that Hobha knows.
#[tokio::test]
async fn thk_07_a_model_nobody_knows_is_sent_no_setting() {
    for service in Service::ALL {
        if service == Service::Ollama {
            continue; // it is asked, see below
        }
        for model in [
            "gpt-5.1-new",
            "claude-opus-5-60",
            "gpt-5-2025",
            "x/gpt-5",
            "",
        ] {
            for thinking in [Usual, Off, Low, Medium, High] {
                let given = sent(service, model, thinking).await;
                assert_eq!(given, json!({}), "{service:?} {model} {thinking:?}");
            }
            let provider = Provider::new(service, "http://localhost:1/v1", None).unwrap();
            let abilities = provider.abilities(model).await;
            assert_eq!(abilities.support, ThinkingSupport::Unknown);
            assert_eq!(abilities.choices, [Usual]);
        }
    }
}

#[tokio::test]
async fn thk_06_it_says_what_a_model_can_do() {
    use ThinkingSupport::*;
    for (service, model, support, choices) in [
        (
            Service::Anthropic,
            "claude-haiku-5-5",
            CanTurnOff,
            vec![Usual, Off, Low, Medium, High],
        ),
        (
            Service::OpenRouter,
            "z-ai/glm-5.3:free",
            LowestIs("low".into()),
            vec![Usual, Low, High],
        ),
        (
            Service::Anthropic,
            "claude-opus-5-6",
            LowestIs("low".into()),
            vec![Usual, Low, Medium, High],
        ),
        // `minimal` is less than "Low", so there is something to choose.
        (
            Service::OpenAi,
            "gpt-5",
            LowestIs("minimal".into()),
            vec![Usual, Off, Low, Medium, High],
        ),
        (
            Service::Nvidia,
            "nvidia/nemotron-3.5-lightning-30b-a3b",
            CanTurnOff,
            vec![Usual, Off],
        ),
        (
            Service::Nvidia,
            "stepfun-ai/step-5-preview",
            AlwaysOn,
            vec![Usual],
        ),
        (Service::OpenAi, "gpt-4.1", NeverThinks, vec![Usual]),
    ] {
        let provider = Provider::new(service, "http://localhost:1/v1", None).unwrap();
        let expected = ModelAbilities { support, choices };
        assert_eq!(provider.abilities(model).await, expected, "{model}");
    }
}

fn json_reply(body: &Value) -> String {
    error(
        "200 OK",
        "content-type: application/json\r\n",
        &body.to_string(),
    )
}

/// Models on this computer have any name. Ollama says itself what they can do.
#[tokio::test]
async fn thk_07_ollama_is_asked_about_its_models() {
    let thinking = |values: Value, default: Value| json!({ "capabilities": ["thinking"], "thinking": { "values": values, "default": default } });
    use ThinkingSupport::*;
    for (about, support, choices, off) in [
        (
            thinking(json!([false, true]), json!(true)),
            CanTurnOff,
            vec![Usual, Off],
            json!("none"),
        ),
        (
            thinking(json!(["low", "medium", "high"]), json!("medium")),
            LowestIs("low".into()),
            vec![Usual, Low, Medium, High],
            json!("low"),
        ),
        (
            thinking(json!([true]), json!(true)),
            AlwaysOn,
            vec![Usual],
            Value::Null,
        ),
        (
            thinking(json!([false]), json!(false)),
            NeverThinks,
            vec![Usual],
            Value::Null,
        ),
        // A model that somebody made without the part that thinks.
        (
            json!({ "capabilities": ["completion"] }),
            NeverThinks,
            vec![Usual],
            Value::Null,
        ),
        (
            json!({ "capabilities": ["completion", "thinking"] }),
            Unknown,
            vec![Usual],
            Value::Null,
        ),
        (
            json!({ "error": "strange" }),
            Unknown,
            vec![Usual],
            Value::Null,
        ),
        (json!([1]), Unknown, vec![Usual], Value::Null),
    ] {
        let answers = vec![json_reply(&about), json_reply(&about), ok("data: {}\n\n")];
        let (address, server) = serve_each(answers).await;
        let provider = Provider::new(Service::Ollama, &address, None).unwrap();
        let abilities = provider.abilities("some/model:4b").await;
        assert_eq!(abilities, ModelAbilities { support, choices }, "{about}");
        let request = ChatRequest {
            thinking: Off,
            ..request("some/model:4b")
        };
        ask(&provider, request).await;
        let sent = server.await.unwrap();
        assert!(sent[0].starts_with("POST /api/show HTTP/1.1"));
        assert_eq!(body_of(&sent[0]), json!({ "model": "some/model:4b" }));
        assert_eq!(body_of(&sent[2])["reasoning_effort"], off, "{about}");
    }
}

/// The conversation is more important than the setting.
#[tokio::test]
async fn thk_07_a_turn_goes_on_if_ollama_says_nothing_about_a_model() {
    let reply = json!({ "choices": [{ "delta": { "content": "Tea" }, "finish_reason": "stop" }] });
    let reply = ok(&format!("data: {reply}\n\n"));
    let (address, server) = serve_each(vec![error("404 Not Found", "", "{}"), reply.clone()]).await;
    let provider = Provider::new(Service::Ollama, &address, None).unwrap();
    let off = ChatRequest {
        thinking: Off,
        ..request("m")
    };
    assert_eq!(text_of(&ask(&provider, off).await), "Tea");
    let sent = server.await.unwrap();
    assert_eq!(body_of(&sent[1])["reasoning_effort"], Value::Null);

    // Nothing has to be known when there is nothing to change.
    let (address, server) = serve_each(vec![reply]).await;
    let provider = Provider::new(Service::Ollama, &address, None).unwrap();
    assert_eq!(text_of(&ask(&provider, request("m")).await), "Tea");
    assert!(server.await.unwrap()[0].starts_with("POST /v1/chat/completions"));
}

/// OpenAI gives summaries of some models only to organizations it has verified.
#[tokio::test]
async fn thk_01_a_refused_summary_does_not_stop_the_conversation() {
    let refusal = json!({ "error": {
        "message": "Your organization must be verified to generate reasoning summaries.",
        "param": "reasoning.summary",
    } });
    let refusal = error("400 Bad Request", "", &refusal.to_string());
    let done = json!({ "type": "response.completed", "response": {} });
    let delta = json!({ "type": "response.output_text.delta", "delta": "Tea" });
    let reply = ok(&format!("data: {delta}\n\ndata: {done}\n\n"));
    let (address, server) = serve_each(vec![refusal, reply.clone(), reply]).await;
    let provider = Provider::new(Service::OpenAi, &address, Some(ApiKey::new(KEY))).unwrap();
    let low = || ChatRequest {
        thinking: Low,
        ..request("gpt-6.3-astra")
    };
    for _ in 0..2 {
        assert_eq!(text_of(&ask(&provider, low()).await), "Tea");
    }
    let sent = server.await.unwrap();
    let settings = sent.iter().map(|sent| body_of(sent)["reasoning"].clone());
    let (with, without) = (
        json!({ "effort": "low", "summary": "auto" }),
        json!({ "effort": "low" }),
    );
    // The second turn no longer tries.
    let expected = [with, without.clone(), without];
    assert_eq!(settings.collect::<Vec<_>>(), expected);
}

/// Another mistake is not hidden by asking twice.
#[tokio::test]
async fn thk_01_other_refusals_are_told_at_once() {
    let refusal = error("400 Bad Request", "", "no such thing");
    let (address, _server) = serve_each(vec![refusal]).await;
    let provider = Provider::new(Service::OpenAi, &address, Some(ApiKey::new(KEY))).unwrap();
    let wait = ask(&provider, request("gpt-6.3-astra"));
    let items = tokio::time::timeout(Duration::from_secs(5), wait).await;
    let refused = matches!(
        items.unwrap()[..],
        [Err(ProviderError::Refused { status: 400, .. })]
    );
    assert!(refused);
}
