//! Google's voices (VOI-02). A text goes there, and its sound comes back.
//!
//! What is sent and expected here follows https://aistudio.google.com/docs/speech-generation, read on 2026-12-29.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::Response;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::reader::take;
use crate::{ApiKey, Provider, ProviderError, Service, Usage, prices};

/// The model that makes the sound (the owner's decision).
pub const SPEECH_MODEL: &str = "gemini-3.8-flash-lite-tts";
/// How many moments of sound make one second.
pub const SPEECH_RATE: usize = 24_000;

/// Somebody waits for this sentence, so it is of no use after this long.
const LONGEST: Duration = Duration::from_secs(20);
/// More than two minutes of sound. One sentence takes at most half a minute.
const MOST_BYTES: usize = 8_000_000;
/// This many tokens are one second of sound, says Google.
const TOKENS_A_SECOND: usize = 25;

/// Reads a text aloud, with one key.
#[derive(Debug, Clone)]
pub struct GeminiSpeech {
    provider: Provider,
    limit: Duration,
}

/// What came back.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// In one channel, from -1 to 1, with [`SPEECH_RATE`] numbers for each second.
    pub sound: Vec<f32>,
    /// Its cost is always known.
    pub usage: Usage,
}

impl GeminiSpeech {
    pub fn new(key: ApiKey) -> Result<GeminiSpeech, ProviderError> {
        let address = Service::Gemini.address().unwrap_or_default();
        GeminiSpeech::at(address, key, LONGEST)
    }

    /// At another address and with another limit, for tests.
    pub fn at(address: &str, key: ApiKey, limit: Duration) -> Result<GeminiSpeech, ProviderError> {
        let provider = Provider::new(Service::Gemini, address, Some(key))?;
        Ok(GeminiSpeech { provider, limit })
    }

    /// `style` says how, in words such as "speaking slowly". Google reads words in angle brackets in `text` as orders, so
    /// whoever calls this has to take them out. The errors never contain the key (SEC-01).
    pub async fn record(
        &self,
        text: &str,
        voice: &str,
        style: Option<&str>,
    ) -> Result<Recording, ProviderError> {
        let asking = async {
            let url = self.provider.url(&["interactions"]);
            let answer = self.provider.send(url, &body(text, voice, style)).await?;
            read(&all_of(answer).await?, text)
        };
        let recording = timeout(self.limit, asking).await;
        recording
            .unwrap_or(Err(ProviderError::Silent(self.limit)))
            .map_err(|error| self.provider.readable(error))
    }
}

fn body(text: &str, voice: &str, style: Option<&str>) -> Value {
    let mut content = json!({ "type": "text", "text": text });
    if let Some(style) = style {
        content["annotations"] = json!([{ "type": "speech_metadata", "style": style }]);
    }
    json!({
        "model": SPEECH_MODEL,
        "input": [{ "type": "user_input", "content": [content] }],
        "response_format": { "type": "audio", "mime_type": "audio/l16", "sample_rate": SPEECH_RATE },
        "generation_config": { "speech_config": [{ "voice": voice }] },
        // Otherwise Google keeps the text, on the paid tier for 55 days.
        "store": false,
    })
}

async fn all_of(mut answer: Response) -> Result<Vec<u8>, ProviderError> {
    let broken = |error: reqwest::Error| ProviderError::Broken(error.to_string());
    let mut bytes = Vec::new();
    while let Some(piece) = answer.chunk().await.map_err(broken)? {
        bytes.extend_from_slice(&piece);
        if bytes.len() > MOST_BYTES {
            return Err(ProviderError::Broken("the sound is too long".into()));
        }
    }
    Ok(bytes)
}

fn read(answer: &[u8], text: &str) -> Result<Recording, ProviderError> {
    let broken = |why: &str| ProviderError::Broken(why.into());
    let mut answer: Value =
        serde_json::from_slice(answer).map_err(|error| ProviderError::Broken(error.to_string()))?;
    let used = take(&mut answer, "/usage");
    let steps = answer["steps"].as_array().into_iter().flatten();
    let mut parts = steps
        .filter(|step| step["type"] == "model_output")
        .flat_map(|step| step["content"].as_array().into_iter().flatten());
    let sound = parts.rfind(|part| part["type"] == "audio");
    let sound = sound.ok_or_else(|| broken("there is no sound in it"))?;
    let form = sound["mime_type"].as_str().unwrap_or("audio/l16");
    if !is_ours(form) {
        return Err(ProviderError::Broken(format!("the sound is {form}")));
    }
    let bytes = sound["data"]
        .as_str()
        .and_then(|data| STANDARD.decode(data).ok());
    let bytes = bytes.ok_or_else(|| broken("the sound cannot be read"))?;
    let (moments, _) = without_header(&bytes).as_chunks::<2>();
    let sound: Vec<f32> = moments
        .iter()
        .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
        .collect();
    if sound.is_empty() {
        return Err(broken("the sound is empty"));
    }
    let usage = usage(&used, text, sound.len());
    Ok(Recording { sound, usage })
}

/// Google can also send it like a telephone, which would only be noise here.
fn is_ours(form: &str) -> bool {
    let form = form.to_lowercase();
    let mut parts = form.split(';').map(str::trim);
    let is_known = matches!(
        parts.next(),
        Some("audio/l16" | "audio/wav" | "audio/x-wav" | "audio/pcm")
    );
    let rate = parts.find_map(|part| part.strip_prefix("rate="));
    is_known && rate.is_none_or(|rate| rate.parse() == Ok(SPEECH_RATE))
}

/// Hobha asks for the bare sound. A WAV file has some words in front of it, and those would be heard as a crack.
fn without_header(bytes: &[u8]) -> &[u8] {
    if !bytes.starts_with(b"RIFF") {
        return bytes;
    }
    // After 12 bytes come parts, each with a name of 4 bytes and its length.
    let mut rest = bytes.get(12..).unwrap_or_default();
    while let Some((head, after)) = rest.split_at_checked(8) {
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if head.starts_with(b"data") {
            return &after[..length.min(after.len())];
        }
        // A part with an odd length is followed by an empty byte.
        rest = after
            .get(length.saturating_add(length % 2)..)
            .unwrap_or_default();
    }
    &[]
}

/// An unknown cost would stop a conversation that has a limit for it (RUN-09). So what Google does not count is
/// calculated from the text and from the length of the sound.
fn usage(used: &Value, text: &str, moments: usize) -> Usage {
    let count = |name: &str| used[name].as_u64().filter(|count| *count > 0);
    let guess = (moments * TOKENS_A_SECOND).div_ceil(SPEECH_RATE) as u64;
    let mut usage = Usage {
        input_tokens: count("total_input_tokens").unwrap_or(text.len() as u64 / 4 + 1),
        output_tokens: count("total_output_tokens").unwrap_or(guess),
        ..Usage::default()
    };
    usage.cost_micros = prices::cost(Service::Gemini, SPEECH_MODEL, &usage);
    usage
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All other tests have an address of their own, so only this one looks at the real one. It sends nothing.
    #[test]
    fn voi_02_the_real_address_is_the_one_on_googles_page() {
        let real = GeminiSpeech::new(ApiKey::new("test-key")).unwrap();
        assert_eq!(
            real.provider.url(&["interactions"]).as_str(),
            "https://generativelanguage.googleapis.com/v1beta/interactions"
        );
        assert_eq!(real.limit, Duration::from_secs(20));
    }
}
