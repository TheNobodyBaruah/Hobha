//! How much a model may be sent (CTX-04).

use hobha_llm::{ChatMessage, ToolCall, ToolSpec, Window};
use serde_json::{Value, json};

use crate::prompt::quote;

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
/// More than this would only take room from what tools give.
const MOST_ASKING: u64 = 1_000;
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

    /// What an agent may be shown again of one step with tools: what it said, and what it asked for.
    #[must_use]
    pub fn for_asking(self) -> u64 {
        (self.for_tools() / 3).min(MOST_ASKING)
    }

    /// What tools may give in one turn, all together.
    #[must_use]
    pub fn for_tools(self) -> u64 {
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
        let calls: u64 = message.calls.iter().map(call_size).sum();
        let results = message.results.iter();
        let results: u64 = results.map(|r| AROUND_A_MESSAGE + tokens(&r.text)).sum();
        AROUND_A_MESSAGE + (tokens(&message.text) + calls).max(kept) + apart + results
    };
    messages.iter().map(one).sum()
}

fn call_size(call: &ToolCall) -> u64 {
    AROUND_A_MESSAGE + tokens(&call.name) + tokens(&call.input.to_string())
}

/// What services add to explain tools to a model, at most.
const AROUND_TOOLS: u64 = 100;

/// How many tokens one more tool takes, in each turn of everybody who has it.
#[must_use]
pub fn tool_size(tool: &ToolSpec) -> u64 {
    let texts = tokens(&tool.name) + tokens(&tool.description);
    AROUND_A_MESSAGE + texts + tokens(&tool.input.to_string())
}

/// How many tokens it takes to tell a model about these tools.
pub(crate) fn tools_size(tools: &[ToolSpec]) -> u64 {
    match tools {
        [] => 0,
        tools => AROUND_TOOLS + tools.iter().map(tool_size).sum::<u64>(),
    }
}

/// What stands around a call and its result, at most.
const AROUND_A_RESULT: u64 = 60;
/// A shorter result would be of no use.
const LEAST_RESULT: u64 = 50;

/// Is there room for one more step with tools: what the agent says and asks for, and a result?
#[must_use]
pub fn may_ask(budget: Budget, used: u64) -> bool {
    let asked = used + budget.for_asking();
    room_for_result(budget, asked).is_some()
}

/// How many tokens the next result may have, if the calls before it in this turn took `used`. It gets half of
/// what is left, so that something remains for another one. `None` if there is no room for any more.
#[must_use]
pub fn room_for_result(budget: Budget, used: u64) -> Option<u64> {
    let left = budget.for_tools().saturating_sub(used);
    let room = [left / 2, left].map(|room| room.saturating_sub(AROUND_A_RESULT));
    room.into_iter().find(|room| *room >= LEAST_RESULT)
}

/// How much room a result takes, with what stands around it and its call.
#[must_use]
pub fn result_size(output: &str) -> u64 {
    AROUND_A_RESULT + tokens(&quote(output))
}

/// How much room it takes to show an agent again what it said and asked for in one step, if the steps before it
/// took `used`. `data` is what its model needs back with that (THK-04).
#[must_use]
pub fn asking_size(
    budget: Budget,
    used: u64,
    said: &str,
    calls: &[ToolCall],
    data: Option<&Value>,
) -> u64 {
    let (said, calls) = shorten_step(budget, said, calls);
    let inputs = calls.iter().map(|call| tokens(&call.input.to_string()));
    let asking = tokens(&said) + inputs.sum::<u64>();
    asking
        + data.map_or(0, |data| {
            data_size(budget, used + asking, data).unwrap_or(0)
        })
}

/// How much room the data of a step takes. `None` if it is not sent, because it would leave too little for what the
/// tools give. It holds the whole calls again, and a service refuses it if anything in it is shortened.
fn data_size(budget: Budget, used: u64, data: &Value) -> Option<u64> {
    let size = tokens(&data.to_string());
    let left = budget.for_tools().saturating_sub(used);
    (size <= left / 2).then_some(size)
}

/// Does the step's data go back to its model? This depends only on the steps before it, so the answer is the
/// same in every later prompt. Claude accepts that a piece is missing only if it was never sent.
pub(crate) fn sends_data(
    budget: Budget,
    used: u64,
    said: &str,
    calls: &[ToolCall],
    data: &Value,
) -> bool {
    let asking = asking_size(budget, used, said, calls, None);
    data_size(budget, used + asking, data).is_some()
}

/// What an agent is shown of its own step. A file that it wrote can be longer than all that it may read. The tool
/// got all of it, but for the agent the start and the end have to do.
pub(crate) fn shorten_step(
    budget: Budget,
    said: &str,
    calls: &[ToolCall],
) -> (String, Vec<ToolCall>) {
    let half = budget.for_asking() / 2;
    let each = half / (calls.len() as u64).max(1);
    let shown = calls.iter().map(|call| ToolCall {
        input: shorten_input(&call.input, each),
        ..call.clone()
    });
    (shorten_text(said, half), shown.collect())
}

fn shorten_input(input: &Value, most: u64) -> Value {
    let mut shown = input.clone();
    let mut length = most;
    while tokens(&shown.to_string()) > most {
        if length < 10 {
            return json!({}); // it is not a long text that makes it so long
        }
        shown = with_short_texts(input, length);
        length = length * 9 / 10;
    }
    shown
}

fn with_short_texts(value: &Value, most: u64) -> Value {
    match value {
        Value::String(text) => shorten_text(text, most).into(),
        Value::Array(all) => all.iter().map(|one| with_short_texts(one, most)).collect(),
        Value::Object(all) => {
            let short =
                |(name, one): (&String, &Value)| (name.clone(), with_short_texts(one, most));
            Value::Object(all.iter().map(short).collect())
        }
        other => other.clone(),
    }
}

fn shorten_text(text: &str, most: u64) -> String {
    const LEFT_OUT: &str = "\n[The app left out the middle here, only for you.]\n";
    match shorten(text, most.saturating_sub(tokens(LEFT_OUT))) {
        _ if tokens(text) <= most => text.to_owned(),
        Some((start, end)) => format!("{start}{LEFT_OUT}{end}"),
        None => text.to_owned(),
    }
}

/// What an agent is given of a result: all of it, or the start and the end.
#[must_use]
pub fn shorten_result(text: &str, most: u64) -> String {
    // The agent gets it with a mark before each line, which takes room as well.
    let mut length = most;
    loop {
        let Some((start, end)) = shorten(text, length) else {
            if tokens(&quote(text)) <= most {
                return text.to_owned();
            }
            length = length * 9 / 10;
            continue;
        };
        let short = format!("{start}\n[…]\n{end}");
        if tokens(&quote(&short)) <= most || length < 10 {
            return short;
        }
        length = length * 9 / 10;
    }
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
