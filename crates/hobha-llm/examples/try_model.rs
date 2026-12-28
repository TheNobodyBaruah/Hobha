//! Asks a real model one question, and then one more about its own answer. Copy `.env.example` to `.env`, put
//! your key in it, and run:
//!
//!     cargo run -p hobha-llm --example try_model
//!     cargo run -p hobha-llm --example try_model nvidia thinkingmachines/inkling-2-mini
//!
//! The key of another service goes on a line of its own, such as `ANTHROPIC_API_KEY`. With an address at the
//! end no key is read, so that any format can be tried with a model on this computer:
//!
//!     cargo run -p hobha-llm --example try_model anthropic llama3.2:3b http://localhost:11434/v1
//!
//! A number after the address is the longest reply allowed, thinking included.
//!
//! `--off`, `--low`, `--medium` or `--high` sets how much it should think:
//!
//!     cargo run -p hobha-llm --example try_model nvidia nvidia/nemotron-3.5-lightning-30b-a3b --off

use std::env;
use std::io::{Write, stdout};
use std::time::Instant;

use futures::StreamExt;
use hobha_llm::*;

const MODEL: &str = "thinkingmachines/inkling-2-small";
const KEY_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env");

#[tokio::main]
async fn main() -> Result<(), ProviderError> {
    let (settings, words): (Vec<_>, Vec<_>) =
        env::args().skip(1).partition(|word| word.starts_with("--"));
    let mut words = words.into_iter();
    let thinking = match settings.first().map(String::as_str) {
        None => Thinking::Usual,
        Some("--off") => Thinking::Off,
        Some("--low") => Thinking::Low,
        Some("--medium") => Thinking::Medium,
        Some("--high") => Thinking::High,
        Some(other) => {
            println!("There is no {other}. Use --off, --low, --medium or --high.");
            return Ok(());
        }
    };
    let name = words.next().unwrap_or_else(|| "nvidia".into());
    let model = words.next().unwrap_or_else(|| MODEL.into());
    let Ok(service) = serde_json::from_value::<Service>(name.clone().into()) else {
        println!("There is no service called {name}.");
        return Ok(());
    };
    let provider = if let Some(address) = words.next().as_deref().or(local(service)) {
        Provider::new(service, address, None)?
    } else {
        let Some(key) = read_key(&format!("{}_API_KEY", name.to_uppercase())) else {
            return Ok(());
        };
        Provider::new(service, service.address().unwrap_or_default(), Some(key))?
    };
    let limit = words.next().and_then(|word| word.parse().ok());
    let mut messages = vec![
        ChatMessage::new(ChatRole::System, "You love tea. Answer in two sentences."),
        ChatMessage::new(ChatRole::User, "Sam: I think coffee is better than tea."),
    ];
    println!("What it can do: {:?}", provider.abilities(&model).await);
    let answer = ask(&provider, &model, &messages, limit, thinking).await?;
    messages.push(answer);
    messages.push(ChatMessage::new(
        ChatRole::User,
        "Sam: Which tea do you mean?",
    ));
    ask(&provider, &model, &messages, limit, thinking).await?;
    Ok(())
}

/// The address of a service that needs no key.
fn local(service: Service) -> Option<&'static str> {
    service.address().filter(|_| !service.needs_key())
}

fn read_key(name: &str) -> Option<ApiKey> {
    // The error itself is not shown, because it can repeat the line with the key (SEC-01).
    if dotenvy::from_path_override(KEY_FILE).is_err_and(|error| !error.not_found()) {
        println!("Cannot read `.env`. The line should look like this: {name}=your-key");
        return None;
    }
    let key = env::var(name).unwrap_or_default();
    if key.trim().is_empty() {
        println!("There is no key yet. Put it in `.env`, after {name}=");
        return None;
    }
    Some(ApiKey::new(&key))
}

/// Prints the answer as it arrives, and gives it back as a message for the next question.
async fn ask(
    provider: &Provider,
    model: &str,
    messages: &[ChatMessage],
    limit: Option<u32>,
    thinking: Thinking,
) -> Result<ChatMessage, ProviderError> {
    let mut reply = provider.stream(ChatRequest {
        model: model.into(),
        messages: messages.to_vec(),
        thinking,
        max_output_tokens: limit.or(Some(4000)),
        tools: Vec::new(),
        may_call: false,
    });
    let start = Instant::now();
    let mut answer = ChatMessage::new(ChatRole::Assistant, "");
    let (mut first_word, mut thoughts, mut summary) = (None, 0, 0);
    println!();
    while let Some(item) = reply.next().await {
        match item? {
            StreamItem::ThoughtDelta(text) => thoughts += text.chars().count(),
            StreamItem::SummaryDelta(text) => summary += text.chars().count(),
            StreamItem::TextDelta(text) => {
                first_word.get_or_insert_with(|| start.elapsed());
                print!("{text}");
                let _ = stdout().flush();
                answer.text.push_str(&text);
            }
            StreamItem::Usage(usage) => println!("\n{usage:?}"),
            StreamItem::ReasoningData(data) => {
                println!("It needs this reply back as it was.");
                answer.reasoning = Some(data);
            }
            StreamItem::CallBegins => {}
            StreamItem::ToolCall(call) => println!("It asks for {}: {}", call.name, call.input),
            StreamItem::Done(reason) => println!("Stopped because: {reason:?}"),
        }
    }
    println!("Letters of thinking: {thoughts}, of a summary: {summary}");
    println!(
        "First word after {first_word:?}, all after {:?}",
        start.elapsed()
    );
    Ok(answer)
}
