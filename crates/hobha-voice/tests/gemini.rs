//! The voices of Google (VOI-02), with a tiny server in the place of Google.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hobha_domain::{Speed, Voice};
use hobha_llm::{ApiKey, GeminiSpeech};
use hobha_voice::{Gemini, RATE, SpeechSynth};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
struct Asked {
    times: AtomicUsize,
    last: Mutex<String>,
}

/// Gives every request the same answer.
async fn google(answer: String) -> (Gemini, Arc<Asked>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Asked::default());
    let counts = asked.clone();
    tokio::spawn(async move {
        loop {
            let (mut connection, _) = listener.accept().await.unwrap();
            counts.times.fetch_add(1, Ordering::Relaxed);
            let mut request = String::new();
            while !request.ends_with('}') {
                let mut piece = [0; 4096];
                let count = connection.read(&mut piece).await.unwrap();
                assert_ne!(count, 0, "the request broke off");
                request.push_str(std::str::from_utf8(&piece[..count]).unwrap());
            }
            *counts.last.lock().unwrap() = request;
            connection.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    let speech = GeminiSpeech::at(&address, ApiKey::new("test-key"), Duration::from_secs(5));
    (Gemini::new(speech.unwrap()), asked)
}

fn says(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nconnection: close\r\n\r\n{body}")
}

/// One second of silence, one of a soft tone, and one of silence.
fn speaks() -> String {
    let tone = (0..RATE).map(|n| ((n as f32 / 10.0).sin() * 1000.0) as i16);
    let silence = || std::iter::repeat_n(0, RATE);
    let sound = silence().chain(tone).chain(silence());
    let bytes: Vec<u8> = sound.flat_map(i16::to_le_bytes).collect();
    let data = STANDARD.encode(bytes);
    let step = format!(
        r#"{{"type":"model_output","content":[{{"type":"audio","mime_type":"audio/l16","data":"{data}"}}]}}"#
    );
    says("200 OK", &format!(r#"{{"steps":[{step}]}}"#))
}

#[tokio::test]
async fn voi_01_voi_05_a_sentence_is_as_loud_as_the_others_and_has_little_silence() {
    let (gemini, asked) = google(speaks()).await;
    let speech = gemini.speak("Tea <b>is</b> 好 good.", Voice::GeminiKore, Speed::Fastest);
    let speech = speech.await.unwrap();
    let seconds = speech.sound.len() as f32 / RATE as f32;
    assert!((1.25..1.35).contains(&seconds), "{seconds}");
    let highest = speech.sound.iter().copied().fold(0.0, f32::max);
    assert!(
        (0.07..0.2).contains(&highest),
        "it was 0.03, and is {highest}"
    );
    assert_eq!(speech.unspoken, ["好"]);
    let spent = speech.spent.unwrap();
    assert_eq!(spent.model, "gemini-3.8-flash-lite-tts");
    assert_eq!(spent.usage.output_tokens, 75);
    assert!(spent.usage.cost_micros.is_some());
    let request = asked.last.lock().unwrap().clone();
    assert!(request.contains(r#""voice":"Kore""#) && request.contains("speaking rapidly"));
    assert!(
        request.contains(r#""text":"Tea b is /b good.""#),
        "{request}"
    );
}

#[tokio::test]
async fn voi_02_nothing_is_sent_if_there_is_nothing_to_say() {
    let (gemini, asked) = google(speaks()).await;
    for nothing in ["", " \n", "***", "<>", "😀", "你好"] {
        let speech = gemini.speak(nothing, Voice::GeminiPuck, Speed::Usual).await;
        let speech = speech.unwrap();
        assert!(speech.sound.is_empty() && speech.spent.is_none());
    }
    assert_eq!(asked.times.load(Ordering::Relaxed), 0);
}

/// Asking again would only be refused again, and could count towards the limit.
#[tokio::test]
async fn voi_07_after_a_limit_google_is_left_alone_for_a_while() {
    for (wait, times) in [("60s", 1), ("0.05s", 2)] {
        let error = format!(r#"{{"error":{{"details":[{{"retryDelay":"{wait}"}}]}}}}"#);
        let (gemini, asked) = google(says("429 Too Many Requests", &error)).await;
        for _ in 0..2 {
            let refused = gemini.speak("Tea.", Voice::GeminiPuck, Speed::Usual).await;
            let refused = refused.unwrap_err();
            let message = "The limit of your Google key for voices is reached.";
            assert_eq!((refused.message, refused.try_again), (message, false));
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(asked.times.load(Ordering::Relaxed), times, "{wait}");
    }
}
