//! How much a model may be sent (CTX-04).

use hobha_llm::{ChatMessage, Window};

/// What an agent reads at most, unless the user chooses another number (the owner's decision).
pub const USUAL_LIMIT: u32 = 32_000;
/// A prompt of less than this could not hold a conversation.
pub const LEAST_LIMIT: u32 = 2_000;
/// No model holds much more.
const MOST_LIMIT: u32 = 1_000_000;

/// The nearest number that makes sense as a limit.
#[must_use]
pub fn reading_limit(chosen: u32) -> u32 {
    chosen.clamp(LEAST_LIMIT, MOST_LIMIT)
}

/// The longest answer that room is kept for, with the thinking before it.
const LONGEST_ANSWER: u64 = 32_000;
/// What services add around each message, at most.
const AROUND_A_MESSAGE: u64 = 8;

/// The most tokens that one prompt may have. A token is a piece of a word, and models count in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    prompt: u64,
}

impl Budget {
    /// `chosen` is the user's number.
    #[must_use]
    pub fn new(chosen: Option<u32>, window: Window) -> Budget {
        let room = window.tokens - (window.tokens / 4).min(LONGEST_ANSWER);
        let prompt = match chosen {
            // The user may know more than a guess.
            Some(chosen) if !window.is_known => u64::from(chosen),
            chosen => u64::from(chosen.unwrap_or(USUAL_LIMIT)).min(room),
        };
        Budget {
            prompt: prompt.max(LEAST_LIMIT.into()),
        }
    }

    #[must_use]
    pub fn prompt(self) -> u64 {
        self.prompt
    }

    /// CTX-01.
    #[must_use]
    pub fn for_files(self) -> u64 {
        self.prompt / 4
    }

    /// CTX-03.
    #[must_use]
    pub fn for_thread(self) -> u64 {
        self.prompt * 6 / 10
    }

    /// Would half of it still hold a conversation?
    #[must_use]
    pub fn can_be_halved(self) -> bool {
        self.prompt >= u64::from(LEAST_LIMIT)
    }

    /// For a service that counted more than was estimated.
    #[must_use]
    pub fn half(self) -> Budget {
        Budget {
            prompt: self.prompt / 2,
        }
    }
}

/// How many tokens a text has. Every model counts in its own way, so this is an estimate on the high side.
///
/// It was fitted to Llama 3.2 and Qwen 3.5, with texts in 12 languages and program code. See
/// `docs/DECISIONS.md`.
#[must_use]
pub fn tokens(text: &str) -> u64 {
    count(text, u64::MAX).0
}

/// The tokens of a text, and where it stopped: at the end, or before the letter that is too much.
fn count(text: &str, most: u64) -> (u64, usize) {
    // In quarters of a token.
    let mut quarters = 0;
    // How long the word is so far, for letters from `a` to `z`.
    let mut word = 0;
    let mut before = ' ';
    for (at, letter) in text.char_indices() {
        let earlier = quarters;
        if letter.is_ascii_alphabetic() {
            word += 1;
            // A word has at least one token, and one more for about every three letters.
            quarters += match word {
                1 => 4,
                2..=3 => 0,
                _ => 1 + u64::from(word % 3 == 0),
            };
        } else {
            word = 0;
            quarters += match letter {
                ' ' if before != ' ' => 0,
                ' ' => 1,
                '0'..='9' => 4,
                '\0'..='\x7f' => 3,
                // European letters, Cyrillic, Arabic and others that need two bytes.
                '\u{80}'..='\u{7ff}' => 3,
                // Bengali and Assamese, Tamil and their neighbours.
                '\u{980}'..='\u{dff}' => 7,
                _ => 4,
            };
        }
        if quarters.div_ceil(4) > most {
            return (earlier.div_ceil(4), at);
        }
        before = letter;
    }
    (quarters.div_ceil(4), text.len())
}

/// The start of a text, with at most this many tokens.
pub(crate) fn beginning(text: &str, most: u64) -> &str {
    &text[..count(text, most).1]
}

/// How many tokens these messages have when they are sent.
#[must_use]
pub fn size(messages: &[ChatMessage]) -> u64 {
    let one = |message: &ChatMessage| {
        let kept = message.reasoning.as_ref();
        // What is kept is sent in place of the text, but only to the service that it came from.
        let kept = kept.map_or(0, |data| tokens(&data.to_string()));
        let apart = message.apart.as_deref().map_or(0, tokens);
        AROUND_A_MESSAGE + tokens(&message.text).max(kept) + apart
    };
    messages.iter().map(one).sum()
}

/// The start and the end of a text that is too long. `None` if it is short enough.
pub(crate) fn shorten(text: &str, most: u64) -> Option<(&str, &str)> {
    if beginning(text, most).len() == text.len() {
        return None;
    }
    let start = beginning(text, most * 2 / 3);
    // Looks only at the very end, because counting a long text again and again takes long.
    let letters = usize::try_from(most * 2).unwrap_or(usize::MAX);
    let last = text[start.len()..].char_indices().rev().take(letters);
    let mut places: Vec<usize> = last.map(|(at, _)| start.len() + at).collect();
    places.reverse();
    let end = places.partition_point(|&at| tokens(&text[at..]) > most / 3);
    let end = places.get(end).copied().unwrap_or(text.len());
    Some((start.trim_end(), text[end..].trim_start()))
}
