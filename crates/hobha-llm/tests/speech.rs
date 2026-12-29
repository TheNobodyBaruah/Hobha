//! Google's voices (VOI-02). A tiny server in this test stands in for Google.

mod common;

use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::*;
use hobha_llm::*;
use serde_json::{Value, json};
use tokio::net::TcpListener;

const SECOND: Duration = Duration::from_secs(1);

fn voice_at(address: &str) -> GeminiSpeech {
    GeminiSpeech::at(address, ApiKey::new(KEY), SECOND).unwrap()
}

async fn ask(response: String) -> (Result<Recording, ProviderError>, String) {
    let (address, sent) = serve(response, 1000).await;
    let recording = voice_at(&address).record("Hello.", "Kore", None).await;
    (recording, sent.await.unwrap())
}

/// An answer as Google's pages show it.
fn answer(sound: &[u8], form: &str, usage: Value) -> String {
    let audio = json!({ "type": "audio", "mime_type": form, "data": STANDARD.encode(sound) });
    let steps = json!([
        { "type": "user_input", "content": [{ "type": "text", "text": "Hello." }] },
        { "type": "model_output", "content": [audio] },
    ]);
    ok(&json!({ "status": "completed", "steps": steps, "usage": usage }).to_string())
}

fn bytes(sound: &[i16]) -> Vec<u8> {
    sound.iter().flat_map(|one| one.to_le_bytes()).collect()
}

/// Otherwise Google keeps what the agents say for up to 55 days.
#[tokio::test]
async fn voi_02_the_request_is_as_google_wants_it_and_nothing_is_kept_there() {
    let sound = answer(&bytes(&[0]), "audio/l16", json!({}));
    let (address, sent) = serve_each(vec![sound.clone(), sound]).await;
    let voice = voice_at(&address);
    voice.record("Hello.", "Kore", None).await.unwrap();
    let slowly = Some("speaking slowly");
    voice.record("Hello.", "Puck", slowly).await.unwrap();
    let sent = sent.await.unwrap();
    assert!(sent[0].starts_with("POST /v1/interactions HTTP/1.1"));
    assert_eq!(
        body_of(&sent[0]),
        json!({
            "model": "gemini-3.8-flash-lite-tts",
            "input": [{ "type": "user_input", "content": [{ "type": "text", "text": "Hello." }] }],
            "response_format": { "type": "audio", "mime_type": "audio/l16", "sample_rate": 24000 },
            "generation_config": { "speech_config": [{ "voice": "Kore" }] },
            "store": false,
        })
    );
    let second = body_of(&sent[1]);
    assert_eq!(second["store"], false);
    assert_eq!(
        second["input"][0]["content"][0]["annotations"],
        json!([{ "type": "speech_metadata", "style": "speaking slowly" }])
    );
}

#[tokio::test]
async fn sec_01_the_key_is_only_in_a_header_and_never_in_an_error() {
    let repeats = |status: &str| {
        let error = json!({ "error": { "message": format!("no: {KEY}") } });
        error_of(status, &error)
    };
    for status in [
        "400 Bad Request",
        "404 Not Found",
        "402 Payment Required",
        "500 Oops",
    ] {
        let (refused, sent) = ask(repeats(status)).await;
        let error = refused.unwrap_err();
        assert!(!format!("{error} {error:?}").contains(KEY), "{error:?}");
        let (head, body) = sent.split_once("\r\n\r\n").unwrap();
        assert!(head.contains(&format!("x-goog-api-key: {KEY}")));
        assert!(!head.lines().next().unwrap().contains(KEY) && !body.contains(KEY));
        assert_eq!(sent.matches(KEY).count(), 1);
    }
    assert!(!format!("{:?}", voice_at("http://127.0.0.1:1")).contains("secret"));
    let open = GeminiSpeech::at("http://example.com", ApiKey::new(KEY), SECOND);
    assert_eq!(open.unwrap_err(), ProviderError::NotEncrypted);
}

fn error_of(status: &str, body: &Value) -> String {
    error(status, "", &body.to_string())
}

#[tokio::test]
async fn voi_02_the_sound_is_read_with_and_without_a_header() {
    let moments = [0, 16384, -32768];
    let mut file =
        b"RIFF\0\0\0\0WAVEfmt \x02\0\0\0\x01\x02LIST\x01\0\0\0a\0data\x06\0\0\0".to_vec();
    file.extend(bytes(&moments));
    file.extend(b"LIST\x02\0\0\0zz");
    for (sound, form) in [
        (bytes(&moments), "audio/l16"),
        (bytes(&moments), "audio/L16; codec=pcm; rate=24000"),
        (file, "audio/wav"),
    ] {
        let (recording, _) = ask(answer(&sound, form, json!({}))).await;
        assert_eq!(recording.unwrap().sound, [0.0, 0.5, -1.0], "{form}");
    }
}

/// Noise would be worse than silence.
#[tokio::test]
async fn voi_07_an_answer_without_the_right_sound_is_an_error() {
    let two = bytes(&[1, 2]);
    for response in [
        answer(&two, "audio/mulaw", json!({})),
        answer(&two, "audio/l16;rate=8000", json!({})),
        answer(&[], "audio/l16", json!({})),
        answer(b"RIFF", "audio/wav", json!({})),
        ok(&json!({ "steps": [{ "type": "model_output", "content": [{ "type": "text", "text": "Hi" }] }] }).to_string()),
        ok(&json!({ "steps": [{ "type": "model_output", "content": [{ "type": "audio", "data": "?" }] }] }).to_string()),
        ok("{}"),
        ok("not JSON"),
    ] {
        let (recording, _) = ask(response.clone()).await;
        let is_broken = matches!(recording, Err(ProviderError::Broken(_)));
        assert!(is_broken, "{recording:?} for {response}");
    }
}

#[tokio::test]
async fn voi_07_a_limit_and_a_wrong_key_are_understood() {
    let limit = json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED",
        "details": [{ "retryDelay": "34.5s" }] } });
    let (reached, _) = ask(error_of("429 Too Many Requests", &limit)).await;
    let retry_after = Some(Duration::from_millis(34_500));
    assert_eq!(reached, Err(ProviderError::RateLimited { retry_after }));
    let wrong = json!({ "error": { "details": [{ "reason": "API_KEY_INVALID" }] } });
    let (refused, _) = ask(error_of("400 Bad Request", &wrong)).await;
    assert_eq!(refused, Err(ProviderError::KeyRefused));
}

/// Somebody waits for each sentence.
#[tokio::test]
async fn voi_07_google_may_not_take_forever() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let limit = Duration::from_millis(100);
    let voice = GeminiSpeech::at(&address, ApiKey::new(KEY), limit).unwrap();
    let began = Instant::now();
    let silent = voice.record("Hello.", "Kore", None).await;
    assert_eq!(silent, Err(ProviderError::Silent(limit)));
    assert!(began.elapsed() < 10 * limit, "{:?}", began.elapsed());
}

/// 1 dollar for a million tokens of text, and 12 for sound. An unknown cost would stop a conversation with a limit.
#[tokio::test]
async fn run_09_the_cost_is_always_known() {
    let second = bytes(&vec![5; SPEECH_RATE + 1]);
    let counted = json!({ "total_input_tokens": 10, "total_output_tokens": 100 });
    for (usage, tokens, cost) in [
        (counted, (10, 100), 1210),
        (json!({}), (2, 26), 314),
        (
            json!({ "total_input_tokens": 0, "total_output_tokens": 0 }),
            (2, 26),
            314,
        ),
    ] {
        let (recording, _) = ask(answer(&second, "audio/l16", usage)).await;
        let usage = recording.unwrap().usage;
        assert_eq!((usage.input_tokens, usage.output_tokens), tokens);
        assert_eq!(usage.cost_micros, Some(cost));
    }
}
