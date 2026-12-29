//! Google's voices the whole way: the app's own server, the real request, and a tiny server in the place of Google that
//! needs some time for each sentence (VOI-02).

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::*;
use hobha_domain::EventPayload;
use hobha_llm::{ApiKey, GeminiSpeech};
use hobha_server::*;
use hobha_testkit::MemoryStore;
use hobha_voice::{CloudVoices, Gemini, RATE, SpeechSynth, VoiceProblem};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::time::sleep;

const TAKES: Duration = Duration::from_millis(400);
const KEY: &str = "test-SECRET-1";

#[derive(Default)]
struct Google {
    asked: Mutex<Vec<Value>>,
    at_once: AtomicUsize,
    most_at_once: AtomicUsize,
}

/// Every sentence is a tone of one second.
async fn speak(
    State(google): State<Arc<Google>>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Json<Value> {
    assert_eq!(headers["x-goog-api-key"], KEY);
    google.asked.lock().unwrap().push(request);
    let now = google.at_once.fetch_add(1, Ordering::Relaxed) + 1;
    google.most_at_once.fetch_max(now, Ordering::Relaxed);
    sleep(TAKES).await;
    google.at_once.fetch_sub(1, Ordering::Relaxed);
    let tone = (0..RATE).map(|n| ((n as f32 / 10.0).sin() * 3000.0) as i16);
    let sound: Vec<u8> = tone.flat_map(i16::to_le_bytes).collect();
    let audio =
        json!({ "type": "audio", "mime_type": "audio/l16", "data": STANDARD.encode(sound) });
    Json(json!({
        "steps": [{ "type": "model_output", "content": [audio] }],
        "usage": { "total_input_tokens": 20, "total_output_tokens": 25 },
    }))
}

/// The real one, only at another address.
struct Near(String);

impl CloudVoices for Near {
    fn open(&self, key: ApiKey) -> Result<Arc<dyn SpeechSynth>, VoiceProblem> {
        let speech = GeminiSpeech::at(&self.0, key, Duration::from_secs(5)).unwrap();
        Ok(Arc::new(Gemini::new(speech)))
    }
}

#[tokio::test]
async fn voi_02_voi_04_a_conversation_with_two_voices_of_google() {
    let google = Arc::new(Google::default());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new()
        .route("/v1beta/interactions", post(speak))
        .with_state(google.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mocks = Mocks {
        reply: says(
            "Honestly, <laugh> almost everybody underestimates the wonderful afternoon tea. \
             Coffee certainly makes hardworking people nervous every morning.",
        ),
        times: 9,
    };
    let api = Api::start(Options {
        cloud_voices: Arc::new(Near(format!("{address}/v1beta"))),
        ..options(Arc::new(MemoryStore::default()), Arc::new(mocks))
    });
    let api = api.await;
    let gemini = json!({ "kind": "gemini", "label": "My Gemini", "address": null, "key": KEY });
    assert!(
        api.post("/api/providers", gemini)
            .await
            .status()
            .is_success()
    );

    let mut new = new_session(&["Sam", "Riya"]);
    new["agents"][0]["voice"] = json!("gemini/Kore");
    new["agents"][1]["voice"] = json!("gemini/Puck");
    new["settings"]["voices"] = json!(true);
    new["settings"]["turn_limit"] = json!(4);
    let session = api.create(new).await;
    let mut stream = api.watch(session.id, 0).await;
    let start = path(session.id, "/start");
    api.done(&start, json!(null)).await;
    let mut began = Vec::new();
    let mut paid = 0;
    while let Some(update) = stream.next().await {
        match update {
            Update::Sentence { agent, .. } => began.push((Instant::now(), agent)),
            Update::VoiceFailed { why, .. } => panic!("{why}"),
            Update::Event { event } => {
                if let EventPayload::UsageRecorded {
                    model, cost_micros, ..
                } = event.payload
                    && model.ends_with("-tts")
                {
                    paid += cost_micros.unwrap();
                }
            }
            _ => {}
        }
    }

    // The marks that were written down before: no gap in a speech, and less than a second between two speakers.
    assert_eq!(began.len(), 8);
    for two in began.windows(2) {
        let between = (two[1].0 - two[0].0).as_secs_f64();
        let silence = between - 1.0;
        let is_same = two[0].1 == two[1].1;
        println!(
            "{} {silence:.2} s",
            if is_same { "inside" } else { "between" }
        );
        // The page can hear of a sentence a few milliseconds early or late.
        let least = if is_same { -0.1 } else { 0.0 };
        assert!((least..1.0).contains(&silence), "{silence}");
    }
    let asked = google.asked.lock().unwrap();
    assert_eq!(asked.len(), 8, "each sentence once");
    assert_eq!(paid, 8 * (20 + 25 * 12));
    assert_eq!(google.most_at_once.load(Ordering::Relaxed), 1);
    for request in asked.iter() {
        assert_eq!(request["store"], false);
        assert!(!request.to_string().contains(['<', '>']), "{request}");
    }
}
