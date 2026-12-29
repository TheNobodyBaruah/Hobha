//! The voices of Google Gemini (VOI-02). Whatever they say is sent to Google.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use hobha_domain::{Speed, Voice};
use hobha_llm::{ApiKey, GeminiSpeech, ProviderError, SPEECH_MODEL, SPEECH_RATE};
use tokio::time::Instant;

use crate::engine::{AFTER_A_SENTENCE, trimmed};
use crate::loudness::level;
use crate::text::readable;
use crate::{RATE, Speech, SpeechSynth, Spent, VoiceProblem};

// Google makes as many numbers for a second as our own voices.
const _: () = assert!(SPEECH_RATE == RATE);

/// How long nobody asks again after a limit was reached, if Google does not say how long that takes.
const USUAL_WAIT: Duration = Duration::from_secs(60);
/// The limit for a day can take many hours. The user may have changed something meanwhile.
const LONGEST_WAIT: Duration = Duration::from_secs(600);

/// Voices that need a key. Nothing is sent before somebody speaks.
pub trait CloudVoices: Send + Sync {
    fn open(&self, key: ApiKey) -> Result<Arc<dyn SpeechSynth>, VoiceProblem>;
}

pub struct Google;

impl CloudVoices for Google {
    fn open(&self, key: ApiKey) -> Result<Arc<dyn SpeechSynth>, VoiceProblem> {
        let speech = GeminiSpeech::new(key).map_err(told)?;
        Ok(Arc::new(Gemini::new(speech)))
    }
}

pub struct Gemini {
    speech: GeminiSpeech,
    /// A limit was reached. Until then Google would only refuse.
    not_before: Mutex<Option<Instant>>,
}

impl Gemini {
    #[must_use]
    pub fn new(speech: GeminiSpeech) -> Gemini {
        Gemini {
            speech,
            not_before: Mutex::default(),
        }
    }
}

#[async_trait]
impl SpeechSynth for Gemini {
    async fn speak(&self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, VoiceProblem> {
        let readable = readable(text);
        let text = without_orders(&readable.text);
        let mut speech = Speech {
            unspoken: readable.unspoken,
            ..Speech::default()
        };
        if !text.contains(char::is_alphanumeric) {
            return Ok(speech); // nothing to say, and so nothing to pay
        }
        let not_before = *self.not_before.lock().unwrap();
        if not_before.is_some_and(|until| Instant::now() < until) {
            return Err(told(ProviderError::RateLimited { retry_after: None }));
        }
        let recording = self.speech.record(&text, &voice.name(), style(speed)).await;
        let mut recording = recording.map_err(|error| {
            if let ProviderError::RateLimited { retry_after } = error {
                let wait = retry_after.unwrap_or(USUAL_WAIT).min(LONGEST_WAIT);
                *self.not_before.lock().unwrap() = Some(Instant::now() + wait);
            }
            told(error)
        })?;
        level(&mut recording.sound);
        speech.sound = trimmed(&recording.sound, AFTER_A_SENTENCE).to_vec();
        speech.spent = Some(Spent {
            model: SPEECH_MODEL,
            usage: recording.usage,
        });
        Ok(speech)
    }
}

/// Google does `<laugh>` instead of reading it. Agents must not be able to give such an order (SEC-03). Always last, on
/// exactly what is sent, because some signs of other scripts only become a bracket on the way.
fn without_orders(text: &str) -> String {
    let text = text.replace(['<', '>'], " ");
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // What was left out before a full stop has left a space there.
    for sign in [".", ",", "!", "?", ";", ":"] {
        text = text.replace(&format!(" {sign}"), sign);
    }
    text
}

/// Google knows no number for the speed, only words (VOI-06). The first and the last are its own examples.
fn style(speed: Speed) -> Option<&'static str> {
    match speed {
        Speed::Slower => Some("speaking slowly"),
        Speed::Usual => None,
        Speed::Faster => Some("speaking a little faster than usual"),
        Speed::Fastest => Some("speaking rapidly"),
    }
}

/// What the user is told (VOI-07).
fn told(error: ProviderError) -> VoiceProblem {
    let message = match &error {
        ProviderError::RateLimited { .. } => "The limit of your Google key for voices is reached.",
        ProviderError::NoCredit(_) => "Your Google account has no credit left for voices.",
        ProviderError::KeyRefused => "Google did not accept your key for its voices.",
        ProviderError::Unavailable(_) => "Google could not be reached. Is this computer online?",
        ProviderError::Busy(_) => "Google's voices are too busy.",
        ProviderError::Silent(_) => "Google's voices took too long.",
        ProviderError::Broken(_) => "Google sent no sound that Hobha can play.",
        _ => "Google did not want to read this aloud.",
    };
    VoiceProblem {
        message,
        // Every other request would only be refused again, or take as long again.
        try_again: matches!(error, ProviderError::Busy(_)),
        details: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(text: &str) -> String {
        without_orders(&readable(text).text)
    }

    /// Whatever an agent writes, Google never gets an order from it.
    #[test]
    fn sec_03_no_text_can_give_orders_to_google() {
        for text in [
            "<laugh> no",
            "＜laugh＞ no",
            "﹤laugh﹥ no",
            "<\u{338}laugh>\u{338} no",
            "≮laugh≯ no",
            "‹laugh› no",
            "〈laugh〉 no",
            "<<laugh>> no",
            "<[laugh](x)> no",
            "[laugh] no",
            "［laugh］ no",
            "&lt;laugh&gt; no",
        ] {
            let sent = sent(text);
            assert!(!sent.contains(['<', '>', '[', ']']), "{text}: {sent}");
            assert!(sent.contains("laugh") && sent.contains("no"), "{sent}");
        }
        assert_eq!(sent("If 3 < 5, **stay**."), "If 3 5, stay.");
    }

    #[test]
    fn voi_06_only_our_own_words_say_how_fast_it_is() {
        let styles = Speed::ALL.map(style);
        assert_eq!(styles[1], None);
        assert_eq!(styles[0], Some("speaking slowly"));
        assert_eq!(styles[3], Some("speaking rapidly"));
    }

    #[test]
    fn voi_07_only_a_busy_service_is_asked_again_at_once() {
        for (error, again) in [
            (ProviderError::Busy("500".into()), true),
            (ProviderError::RateLimited { retry_after: None }, false),
            (ProviderError::KeyRefused, false),
            (ProviderError::NoCredit("no".into()), false),
            (ProviderError::Silent(USUAL_WAIT), false),
            (ProviderError::Broken("no".into()), false),
            (ProviderError::Unavailable("no".into()), false),
        ] {
            assert_eq!(told(error.clone()).try_again, again, "{error}");
        }
    }
}
