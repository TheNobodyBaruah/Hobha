use serde::{Deserialize, Serialize};

/// Whose models they are. Each service has its own address, and expects requests in one of four formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    OpenAi,
    Anthropic,
    Gemini,
    Nvidia,
    DeepSeek,
    MiniMax,
    OpenRouter,
    /// Models on this computer.
    Ollama,
    /// Any other address that offers OpenAI's "Chat Completions" format.
    Other,
}

/// How a service wants to be asked, and how it answers (LLM-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Responses,
    Messages,
    GenerateContent,
    ChatCompletions,
}

impl Service {
    pub const ALL: [Service; 9] = [
        Service::OpenAi,
        Service::Anthropic,
        Service::Gemini,
        Service::Nvidia,
        Service::DeepSeek,
        Service::MiniMax,
        Service::OpenRouter,
        Service::Ollama,
        Service::Other,
    ];

    /// The part of its address that stays the same. `None` if only the user knows it.
    #[must_use]
    pub fn address(self) -> Option<&'static str> {
        Some(match self {
            Service::OpenAi => "https://api.openai.com/v1",
            Service::Anthropic => "https://api.anthropic.com/v1",
            Service::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Service::Nvidia => "https://integrate.api.nvidia.com/v1",
            Service::DeepSeek => "https://api.deepseek.com",
            Service::MiniMax => "https://api.minimax.io/v1",
            Service::OpenRouter => "https://openrouter.ai/api/v1",
            Service::Ollama => "http://localhost:11434/v1",
            Service::Other => return None,
        })
    }

    /// Is a request without a key certain to be refused?
    #[must_use]
    pub fn needs_key(self) -> bool {
        !matches!(self, Service::Ollama | Service::Other)
    }

    /// Does the user mean this model, whose name comes from one of Hobha's lists?
    pub(crate) fn is_model(self, model: &str, name: &str) -> bool {
        let model = match self {
            Service::Gemini => model.trim_start_matches("models/"),
            // What follows is how it is run, such as `:free`.
            Service::OpenRouter => model.split(':').next().unwrap_or_default(),
            _ => model,
        };
        model.strip_prefix(name).is_some_and(is_date)
    }

    pub(crate) fn format(self) -> Format {
        match self {
            Service::OpenAi => Format::Responses,
            Service::Anthropic => Format::Messages,
            Service::Gemini => Format::GenerateContent,
            Service::Nvidia
            | Service::DeepSeek
            | Service::MiniMax
            | Service::OpenRouter
            | Service::Ollama
            | Service::Other => Format::ChatCompletions,
        }
    }
}

/// Nothing, or a date such as `-2026-04-23` or `-20260423`. Any other ending is another model.
fn is_date(ending: &str) -> bool {
    let numbers = ending.replace('-', "");
    let is_number = numbers.len() == 8 && numbers.bytes().all(|b| b.is_ascii_digit());
    ending.is_empty() || (ending.starts_with('-') && is_number)
}
