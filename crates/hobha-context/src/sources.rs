//! What to look for in files, and which places in them a message names (CTX-01, CTX-05).

use hobha_domain::{AgentId, EventPayload, Reading, Source};

use crate::story::Story;

/// How many of the newest messages the search looks at, and how much of each, in letters.
const NEWEST: usize = 3;
const LONGEST: usize = 500;

/// What to look for before a turn: the topic, and what was said last.
#[must_use]
pub fn search_question(story: &Story, agent: AgentId) -> String {
    let moments = story.moments(agent);
    let said = moments
        .iter()
        .rev()
        .filter_map(|moment| match moment.reading {
            Reading::All(EventPayload::MessageCommitted { text, .. }) => Some(text),
            _ => None,
        });
    let mut question = story.setup.topic.clone();
    for text in said.take(NEWEST) {
        question.push('\n');
        question.extend(text.chars().take(LONGEST));
    }
    question
}

/// The sources behind `[3]` or `[3, 5]` in a text, in the order in which they are named.
///
/// A model may make up a number. So only those count that `agent` was given for this answer or by one of its
/// tools, or that somebody named rightly before.
#[must_use]
pub fn named_sources(text: &str, given: &[Source], story: &Story, agent: AgentId) -> Vec<Source> {
    let moments = story.moments(agent);
    let mut named: Vec<Source> = Vec::new();
    // What stands between `[` and the next `]`, for each `[`.
    let brackets = text
        .split('[')
        .skip(1)
        .filter_map(|after| Some(after.split_once(']')?.0));
    for number in brackets.flat_map(|inside| inside.split([',', ';'])) {
        let Ok(number) = number.trim().parse::<u32>() else {
            continue;
        };
        if named.iter().any(|source| source.number == number) {
            continue;
        }
        let earlier = moments.iter().filter_map(|moment| match moment.reading {
            Reading::All(
                EventPayload::MessageCommitted { sources, .. }
                // Only its own ones can be read.
                | EventPayload::ToolCallFinished { sources, .. },
            ) => Some(sources),
            _ => None,
        });
        let mut known = given.iter().chain(earlier.flatten());
        named.extend(known.find(|source| source.number == number).cloned());
    }
    named
}
