//! The adapter against a tiny server inside the test. No real provider is ever called.
//!
//! `fixtures/nim_reasoning.txt` was written by hand from NVIDIA's description of its API.

use std::time::Duration;

use futures::StreamExt;
use hobha_llm::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const KEY: &str = "nvapi-very-secret";
const REPLY: &str = include_str!("fixtures/nim_reasoning.txt");

/// Answers one request with exactly these bytes, cut into pieces of `size`. Gives back the address,
/// and what it was sent.
async fn serve(response: String, size: usize) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        connection.set_nodelay(true).unwrap();
        let request = read_request(&mut connection).await;
        for piece in response.as_bytes().chunks(size) {
            connection.write_all(piece).await.unwrap();
            tokio::task::yield_now().await;
        }
        request
    });
    (address, server)
}

async fn read_request(connection: &mut TcpStream) -> String {
    let mut request = Vec::new();
    loop {
        let mut piece = [0; 4096];
        let count = connection.read(&mut piece).await.unwrap();
        request.extend_from_slice(&piece[..count]);
        let text = String::from_utf8_lossy(&request).to_string();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.lines().find_map(|line| {
                line.to_lowercase()
                    .strip_prefix("content-length: ")?
                    .parse()
                    .ok()
            });
            if body.len() >= length.unwrap_or(0) {
                return text;
            }
        }
        assert_ne!(count, 0, "the request broke off");
    }
}

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{body}")
}

fn error(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{headers}connection: close\r\n\r\n{body}")
}

fn request() -> ChatRequest {
    let message = |role, text: &str| ChatMessage {
        role,
        text: text.into(),
    };
    ChatRequest {
        model: "thinkingmachines/inkling-2-small".into(),
        messages: vec![
            message(ChatRole::System, "You like tea."),
            message(ChatRole::Assistant, "Hello."),
            message(ChatRole::User, "Tea or coffee?"),
        ],
        reasoning_effort: None,
        max_output_tokens: None,
    }
}

type Items = Vec<Result<StreamItem, ProviderError>>;

async fn ask(address: &str, request: ChatRequest) -> Items {
    let provider = OpenAiCompatible::new(address, Some(ApiKey::new(KEY))).unwrap();
    let reply = provider.stream(request).collect();
    let limit = Duration::from_secs(10);
    tokio::time::timeout(limit, reply)
        .await
        .expect("no hanging")
}

async fn ask_for(response: String) -> Items {
    let (address, _server) = serve(response, 4096).await;
    ask(&address, request()).await
}

fn text_of(items: &Items) -> String {
    let text = items.iter().filter_map(|item| match item {
        Ok(StreamItem::TextDelta(text)) => Some(text.as_str()),
        _ => None,
    });
    text.collect()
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
async fn thk_05_a_thinking_setting_is_sent_when_asked_for() {
    let (address, server) = serve(ok(REPLY), 4096).await;
    let request = ChatRequest {
        reasoning_effort: Some("none".into()),
        max_output_tokens: Some(500),
        ..request()
    };
    ask(&address, request).await;
    let sent = server.await.unwrap();
    assert!(sent.contains(r#""reasoning_effort":"none""#));
    assert!(sent.contains(r#""max_tokens":500"#));
}

#[tokio::test]
async fn run_10_errors_say_whether_to_try_again() {
    let wait = Some(Duration::from_secs(7));
    let cases = [
        (
            error("401 Unauthorized", "", "no"),
            ProviderError::KeyRefused,
            false,
        ),
        (
            error("403 Forbidden", "", "no"),
            ProviderError::KeyRefused,
            false,
        ),
        (
            error("429 Too Many Requests", "retry-after: 7\r\n", ""),
            ProviderError::RateLimited { retry_after: wait },
            true,
        ),
        (
            error("422 Unprocessable Entity", "", "unknown setting"),
            ProviderError::Refused {
                status: 422,
                message: "unknown setting".into(),
            },
            false,
        ),
    ];
    for (response, expected, retry) in cases {
        assert_eq!(expected.worth_retrying(), retry);
        assert_eq!(ask_for(response).await, [Err(expected)]);
    }
    let items = ask_for(error("503 Service Unavailable", "", "")).await;
    let [Err(busy @ ProviderError::Busy(_))] = &items[..] else {
        panic!("{items:?}");
    };
    assert!(busy.worth_retrying());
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
        let provider = OpenAiCompatible::with_silence_limit(&address, None, limit).unwrap();
        let reply = provider.stream(request()).collect();
        let items: Items = tokio::time::timeout(Duration::from_secs(10), reply)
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
        assert_eq!(ask_for(ok(&body)).await, [Ok(StreamItem::Done(expected))]);
    }
}

/// Postgres refuses this character, so one would stop a conversation from being saved.
#[tokio::test]
async fn hist_01_null_characters_are_removed() {
    let body = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"a\\u0000b\",\"reasoning_content\":\"\\u0000\"},\"finish_reason\":\"stop\"}]}\n\n";
    let items = ask_for(ok(body)).await;
    let done = Ok(StreamItem::Done(StopReason::Finished));
    assert_eq!(items, [Ok(StreamItem::TextDelta("ab".into())), done]);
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
    let provider = OpenAiCompatible::new(&address, None).unwrap();
    let mut reply = provider.stream(request());
    assert!(reply.next().await.unwrap().is_ok());
    drop(reply);
    let hung_up = tokio::time::timeout(Duration::from_secs(2), server).await;
    let read = hung_up.expect("within 2 seconds").unwrap();
    assert!(matches!(read, Ok(0) | Err(_)));
}

#[test]
fn sec_01_a_key_is_never_printed() {
    let key = ApiKey::new(KEY);
    assert!(!format!("{key:?}").contains("secret"));
    let provider = OpenAiCompatible::new("https://example.com/v1", Some(key)).unwrap();
    assert!(!format!("{provider:?}").contains("secret"));
}

#[tokio::test]
async fn sec_01_a_key_repeated_by_the_provider_is_hidden() {
    let body = format!("bad request with key {KEY}");
    let refused = ask_for(error("400 Bad Request", "", &body)).await;
    let inside = format!("data: {{\"error\":{{\"message\":\"key {KEY} expired\"}}}}\n\n");
    let broken = ask_for(ok(&inside)).await;
    for items in [refused, broken] {
        let Err(error) = &items[0] else {
            panic!("expected an error")
        };
        assert!(!format!("{error} {error:?}").contains("secret"));
    }
}

#[test]
fn sec_01_a_key_is_only_sent_over_an_encrypted_connection() {
    let with_key = |address: &str| OpenAiCompatible::new(address, Some(ApiKey::new(KEY))).err();
    let not_encrypted = Some(ProviderError::NotEncrypted);
    assert_eq!(with_key("http://example.com/v1"), not_encrypted);
    assert_eq!(with_key("http://192.168.1.5:11434/v1"), not_encrypted);
    assert_eq!(with_key("http://127.0.0.1.example.com/v1"), not_encrypted);
    assert_eq!(with_key("https://integrate.api.nvidia.com/v1"), None);
    // These never leave this computer.
    for local in ["localhost:11434", "127.0.0.1:11434", "[::1]:11434"] {
        assert_eq!(with_key(&format!("http://{local}/v1")), None);
    }
    // Without a key there is nothing to steal.
    assert!(OpenAiCompatible::new("http://192.168.1.5:11434/v1", None).is_ok());
    assert_eq!(with_key("not an address"), Some(ProviderError::BadAddress));
    assert_eq!(
        with_key("file:///etc/passwd"),
        Some(ProviderError::BadAddress)
    );
}

/// A redirect could lead the key, or the conversation, to somewhere the user never chose.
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

#[tokio::test]
async fn sec_01_redirects_are_not_followed() {
    let elsewhere = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let location = format!("location: http://{}/\r\n", elsewhere.local_addr().unwrap());
    let items = ask_for(error("307 Temporary Redirect", &location, "")).await;
    assert!(matches!(
        items[..],
        [Err(ProviderError::Refused { status: 307, .. })]
    ));
    let visit = tokio::time::timeout(Duration::from_millis(100), elsewhere.accept()).await;
    assert!(visit.is_err(), "nobody should connect");
}
