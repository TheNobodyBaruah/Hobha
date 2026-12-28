//! A whole conversation as one file (HIST-07).

use chrono::{DateTime, Local, NaiveDate, Utc};
use hobha_domain::{
    Author, CancelReason, Event, EventPayload, SessionId, SessionKind, Source, Visibility,
};
use hobha_store::StoreError;
use serde::Serialize;
use uuid::Uuid;

use crate::api::read;
use crate::problem::Problem;
use crate::rooms::Rooms;
use crate::wire::SessionView;

/// Longer topics are cut, because Windows does not allow every length.
const LONGEST_TOPIC: usize = 60;

/// What the user saves: a name to suggest, and the text of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub file_name: String,
    pub json: String,
}

/// The file. Other programs read it, so `version` goes up when a field is renamed or removed.
#[derive(Serialize)]
struct File {
    format: &'static str,
    version: u32,
    exported_at: DateTime<Utc>,
    /// Topic, settings, and every agent with its instructions.
    conversation: SessionView,
    services: Vec<Service>,
    totals: Totals,
    /// What was said, with names. The same messages are in `events`.
    messages: Vec<Message>,
    /// Everything that happened, with the agents' thoughts.
    events: Vec<Event>,
}

/// Where an agent's model runs. Its address and its key stay out of the file.
#[derive(Serialize)]
struct Service {
    id: Uuid,
    name: String,
}

#[derive(Default, Serialize)]
struct Totals {
    input_tokens: u64,
    output_tokens: u64,
    /// Millionths of a US dollar, as far as it is known.
    cost_micros: u64,
    /// The cost of at least one reply is not known.
    cost_unknown: bool,
}

#[derive(Serialize)]
struct Message {
    at: DateTime<Utc>,
    from: String,
    to: Option<String>,
    text: String,
    cut_off: bool,
    /// What `[1]` in the text means.
    sources: Vec<Source>,
}

pub async fn export(rooms: &Rooms, id: SessionId) -> Result<Exported, Problem> {
    let (conversation, mut events) = read(rooms, id).await?;
    // Some data from providers is only for them, and nobody can read it.
    events.retain(|event| event.payload.visibility() != Visibility::Internal);
    for event in &mut events {
        // The text of an error comes from outside, and can have the address of the service in it.
        if let EventPayload::TurnCancelled { reason, .. } = &mut event.payload
            && let Some(CancelReason::Failed(why)) = reason
        {
            *why = "The model did not answer.".into();
        }
        if let EventPayload::MessagesLeftOut { why, .. } = &mut event.payload {
            *why = "The model did not answer.".into();
        }
    }

    // Also those that answered in an after-talk only for a while (AFT-07).
    let chosen = events.iter().filter_map(|event| match event.payload {
        EventPayload::ModelChanged { provider, .. } => Some(provider),
        _ => None,
    });
    let agents = conversation.agents.iter();
    let used: Vec<Uuid> = agents
        .filter_map(|agent| agent.provider)
        .chain(chosen)
        .collect();
    let mut services = Vec::new();
    for provider in rooms.saved.providers().await? {
        if used.contains(&provider.id) {
            services.push(Service {
                id: provider.id,
                name: provider.label,
            });
        }
    }

    let file = File {
        format: "hobha-conversation",
        version: 1,
        exported_at: rooms.clock().now(),
        services,
        totals: totals(&events),
        messages: messages(&conversation, &events),
        conversation,
        events,
    };
    let json = serde_json::to_string_pretty(&file).map_err(StoreError::Damaged)?;
    Ok(Exported {
        file_name: file_name(
            &title(&file.conversation),
            // The day it was where the user is.
            file.conversation
                .created_at
                .with_timezone(&Local)
                .date_naive(),
        ),
        json,
    })
}

/// A private talk has the topic of its conversation, and their files must not have the same name.
fn title(conversation: &SessionView) -> String {
    match (&conversation.kind, conversation.agents.first()) {
        (SessionKind::Aftertalk, Some(agent)) => {
            format!("Private talk with {}, {}", agent.name, conversation.topic)
        }
        _ => conversation.topic.clone(),
    }
}

fn totals(events: &[Event]) -> Totals {
    let mut totals = Totals::default();
    for event in events {
        if let EventPayload::UsageRecorded {
            input_tokens,
            output_tokens,
            cost_micros,
            ..
        } = event.payload
        {
            totals.input_tokens += input_tokens;
            totals.output_tokens += output_tokens;
            totals.cost_micros += cost_micros.unwrap_or(0);
            totals.cost_unknown |= cost_micros.is_none();
        }
    }
    totals
}

fn messages(conversation: &SessionView, events: &[Event]) -> Vec<Message> {
    let name = |author: Author| match author {
        Author::User => conversation.user_name.clone().unwrap_or("User".into()),
        Author::Agent(id) => {
            let mut agents = conversation.agents.iter();
            let agent = agents.find(|agent| agent.id == id);
            agent.map_or_else(|| id.0.to_string(), |agent| agent.name.clone())
        }
    };
    let said = events.iter().filter_map(|event| match &event.payload {
        EventPayload::MessageCommitted {
            author,
            text,
            to,
            cut_off,
            sources,
            ..
        } => Some(Message {
            at: event.at,
            from: name(*author),
            to: to.map(|agent| name(Author::Agent(agent))),
            text: text.clone(),
            cut_off: *cut_off,
            sources: sources.clone(),
        }),
        _ => None,
    });
    said.collect()
}

/// Such as `Is tea better than coffee 2026-12-26.json`. The date also keeps a topic such as `CON` from
/// becoming a name that Windows has for itself.
fn file_name(topic: &str, created: NaiveDate) -> String {
    let allowed = |letter: char| !letter.is_control() && !r#"<>:"/\|?*"#.contains(letter);
    let letters: String = topic
        .chars()
        .map(|letter| if allowed(letter) { letter } else { ' ' })
        .collect();
    let words: Vec<&str> = letters.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(LONGEST_TOPIC).collect();
    let topic = short.trim_matches([' ', '.']);
    let topic = if topic.is_empty() {
        "Conversation"
    } else {
        topic
    };
    format!("{topic} {}.json", created.format("%Y-%m-%d"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hist_07_the_suggested_file_name_works_on_every_system() {
        let day = "2026-12-26".parse().unwrap();
        for (topic, name) in [
            ("Is tea better?", "Is tea better 2026-12-26.json"),
            (r#"a/b\c: <"d"> | e*"#, "a b c d e 2026-12-26.json"),
            ("../../etc", "etc 2026-12-26.json"),
            ("CON", "CON 2026-12-26.json"),
            ("চাহ\nভাল?", "চাহ ভাল 2026-12-26.json"),
            ("...", "Conversation 2026-12-26.json"),
        ] {
            assert_eq!(file_name(topic, day), name);
        }
        let long = file_name(&"tea ".repeat(100), day);
        assert!(long.chars().count() < 80);
    }
}
