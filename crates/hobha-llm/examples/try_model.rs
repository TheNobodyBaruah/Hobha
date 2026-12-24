//! Asks a real model one question, with thinking off and then on. Run it yourself, in your own
//! terminal, so that nobody else sees the key:
//!
//!     read -rs NVIDIA_API_KEY && export NVIDIA_API_KEY     (paste the key, then press Enter)
//!     cargo run -p hobha-llm --example try_model
//!     unset NVIDIA_API_KEY

use std::env;
use std::io::{Write, stdout};
use std::time::Instant;

use futures::StreamExt;
use hobha_llm::*;

const ADDRESS: &str = "https://integrate.api.nvidia.com/v1";
const MODEL: &str = "thinkingmachines/inkling-2-small";

#[tokio::main]
async fn main() -> Result<(), ProviderError> {
    let Ok(key) = env::var("NVIDIA_API_KEY") else {
        println!("Set NVIDIA_API_KEY first. The top of this file shows how.");
        return Ok(());
    };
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
