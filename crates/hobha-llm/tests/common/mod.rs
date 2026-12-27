//! A tiny server inside the test. No real provider is ever called.

#![allow(dead_code)] // each test file uses only some of this

use std::time::Duration;

use futures::StreamExt;
use hobha_llm::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

pub const KEY: &str = "test-very-secret";

pub type Items = Vec<Result<StreamItem, ProviderError>>;

/// Answers one request with exactly these bytes, cut into pieces of `size`. Gives back the address,
/// and what it was sent.
pub async fn serve(response: String, size: usize) -> (String, JoinHandle<String>) {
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

/// Answers one request after another, each with the next of these. Gives back what it was sent.
pub async fn serve_each(responses: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for response in responses {
            let (mut connection, _) = listener.accept().await.unwrap();
            requests.push(read_request(&mut connection).await);
            connection.write_all(response.as_bytes()).await.unwrap();
        }
        requests
    });
    (address, server)
}

pub async fn read_request(connection: &mut TcpStream) -> String {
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

pub fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{body}")
}

pub fn error(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{headers}connection: close\r\n\r\n{body}")
}

/// Everything in the reply. A test never waits longer than 10 seconds for it.
pub async fn ask(provider: &Provider, request: ChatRequest) -> Items {
    let reply = provider.stream(request).collect();
    tokio::time::timeout(Duration::from_secs(10), reply)
        .await
        .expect("no hanging")
}

/// Asks a service that answers with exactly this. Gives back the reply, and what the service was sent.
pub async fn talk(service: Service, response: String, request: ChatRequest) -> (Items, String) {
    let (address, server) = serve(response, 4096).await;
    let provider = Provider::new(service, &address, Some(ApiKey::new(KEY))).unwrap();
    let items = ask(&provider, request).await;
    (items, server.await.unwrap())
}

/// The JSON in a request.
pub fn body_of(sent: &str) -> serde_json::Value {
    let (_, body) = sent.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

pub fn text_of(items: &Items) -> String {
    let text = items.iter().filter_map(|item| match item {
        Ok(StreamItem::TextDelta(text)) => Some(text.as_str()),
        _ => None,
    });
    text.collect()
}

/// What has to be sent back to the same model (THK-04).
pub fn kept(items: &Items) -> Option<serde_json::Value> {
    items.iter().find_map(|item| match item {
        Ok(StreamItem::ReasoningData(data)) => Some(data.clone()),
        _ => None,
    })
}

pub fn request(model: &str) -> ChatRequest {
    ChatRequest {
        model: model.into(),
        messages: vec![
            ChatMessage::new(ChatRole::System, "You like tea."),
            ChatMessage::new(ChatRole::User, "Hello."),
            ChatMessage::new(ChatRole::Assistant, "Good morning."),
            ChatMessage::new(ChatRole::User, "Tea or coffee?"),
        ],
        thinking: Thinking::Usual,
        max_output_tokens: None,
        tools: Vec::new(),
        may_call: false,
    }
}

/// The same request, but with what the model needs back in its own message.
pub fn request_with(model: &str, data: serde_json::Value) -> ChatRequest {
    let mut request = request(model);
    request.messages[2].reasoning = Some(data);
    request
}
