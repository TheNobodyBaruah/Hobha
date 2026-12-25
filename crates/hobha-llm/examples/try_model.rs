//! Asks a real model one question, with thinking off and then on. Copy `.env.example` to `.env`, put
//! your key in it, and run:
//!
//!     cargo run -p hobha-llm --example try_model

use std::env;
use std::io::{Write, stdout};
use std::time::Instant;

use futures::StreamExt;
use hobha_llm::*;

const ADDRESS: &str = "https://integrate.api.nvidia.com/v1";
const MODEL: &str = "thinkingmachines/inkling-2-small";
const KEY_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env");

#[tokio::main]
async fn main() -> Result<(), ProviderError> {
    // The error itself is not shown, because it can repeat the line with the key (SEC-01).
    if dotenvy::from_path_override(KEY_FILE).is_err_and(|error| !error.not_found()) {
        println!("Cannot read `.env`. The line should look like this: NVIDIA_API_KEY=your-key");
        return Ok(());
    }
    let key = env::var("NVIDIA_API_KEY").unwrap_or_default();
    if key.trim().is_empty() {
        println!("There is no key yet. Put it in `.env`, after NVIDIA_API_KEY=");
        return Ok(());
    }
    let provider = OpenAiCompatible::new(ADDRESS, Some(ApiKey::new(&key)))?;
    for effort in ["none", "high"] {
        println!("\n===== thinking: {effort} =====");
        if let Err(error) = ask(&provider, effort).await {
            println!("\nFAILED: {error}");
        }
    }
    Ok(())
}

async fn ask(provider: &OpenAiCompatible, effort: &str) -> Result<(), ProviderError> {
    let message = |role, text: &str| ChatMessage {
        role,
        text: text.into(),
    };
    let mut reply = provider.stream(ChatRequest {
        model: MODEL.into(),
        messages: vec![
            message(ChatRole::System, "You love tea. Answer in two sentences."),
            message(ChatRole::User, "Sam: I think coffee is better than tea."),
        ],
        reasoning_effort: Some(effort.into()),
        max_output_tokens: Some(4000),
    });
    let start = Instant::now();
    let (mut first_word, mut thought_letters) = (None, 0);
    while let Some(item) = reply.next().await {
        match item? {
            StreamItem::ThoughtDelta(thought) => thought_letters += thought.chars().count(),
            StreamItem::TextDelta(text) => {
                first_word.get_or_insert_with(|| start.elapsed());
                print!("{text}");
                let _ = stdout().flush();
            }
            StreamItem::Usage(usage) => println!("\n{usage:?}"),
            StreamItem::Done(reason) => println!("Stopped because: {reason:?}"),
        }
    }
    println!("Letters of thinking, kept apart from the answer: {thought_letters}");
    println!(
        "First word after {first_word:?}, all after {:?}",
        start.elapsed()
    );
    Ok(())
}
