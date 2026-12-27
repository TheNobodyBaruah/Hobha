//! `recall`: an agent looks for what was said in its own conversation (TOOL-01).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hobha_domain::{AgentId, Author, Event, EventPayload, Reading, Seq, Session, SessionId};
use hobha_store::{EventStore, NewSession, StoreError};
use hobha_tools::{About, Granted, Mode, Output, Tool, ToolError};
use serde::Deserialize;
use serde_json::json;

use crate::documents::Library;

pub const RECALL: &str = "recall";

/// Each agent has its own, so what a model writes cannot change whose memory it is.
pub struct Recall {
    about: About,
    store: Arc<dyn EventStore>,
    library: Arc<Library>,
    session: SessionId,
    agent: AgentId,
    /// What everybody is called.
    names: Vec<(AgentId, String)>,
    user_name: String,
}

#[derive(Deserialize)]
struct Input {
    search: String,
}

impl Recall {
    pub fn new(
        store: Arc<dyn EventStore>,
        library: Arc<Library>,
        setup: &NewSession,
        agent: AgentId,
    ) -> Recall {
        let agents = setup.agents.iter();
        Recall {
            about: Recall::describe(),
            store,
            library,
            session: setup.id,
            agent,
            names: agents.map(|agent| (agent.id, agent.name.clone())).collect(),
            user_name: setup.user_name.clone().unwrap_or("The user".into()),
        }
    }

    pub fn describe() -> About {
        About {
            name: RECALL.into(),
            description:
                "Searches everything that was said in this conversation, also what you do not see any more."
                    .into(),
            input: json!({
                "type": "object",
                "properties": {
                    "search": { "type": "string", "description": "What to look for" },
                },
                "required": ["search"],
            }),
            dangerous: false,
            usual: Mode::Allow,
            time_limit: Duration::from_secs(30),
        }
    }

    async fn search(&self, words: &str) -> Result<String, StoreError> {
        let events = self.store.events(self.session).await?;
        let session = Session::replay(&events).map_err(StoreError::Refused)?;
        let said = messages(&events);
        let heard = heard(&session, &events, self.agent);
        let texts: Vec<(Seq, String)> = said
            .iter()
            .map(|(seq, _, text)| (*seq, (*text).to_owned()))
            .collect();
        let found = self.library.recall(self.session, &texts, &heard, words);
        let mut answers = Vec::new();
        for piece in found.await? {
            let place = said.iter().position(|(seq, _, _)| *seq == piece.message);
            let Some(place) = place else { continue };
            let who = self.name(said[place].1);
            let (number, all) = (place + 1, said.len());
            answers.push(format!("{who}, message {number} of {all}:\n{}", piece.text));
        }
        if answers.is_empty() {
            return Ok("Nobody has said anything about that.".into());
        }
        Ok(answers.join("\n\n"))
    }

    fn name(&self, author: Author) -> &str {
        match author {
            Author::User => &self.user_name,
            Author::Agent(id) => {
                let known = self.names.iter().find(|(agent, _)| *agent == id);
                known.map_or("Somebody", |(_, name)| name)
            }
        }
    }
}

#[async_trait]
impl Tool for Recall {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let Input { search } = granted.input(self)?;
        if search.trim().is_empty() {
            return Err(ToolError::BadInput("search must not be empty".into()));
        }
        let found = self.search(&search).await.map_err(|error| {
            eprintln!("What was said cannot be searched: {error}");
            ToolError::Failed("This cannot be searched now.".into())
        })?;
        Ok(Output::text(found))
    }
}

/// Is there anything that an agent does not see in full any more?
pub fn something_is_gone(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event.payload,
            EventPayload::SummaryCreated { .. } | EventPayload::MessagesLeftOut { .. }
        )
    })
}

fn messages(events: &[Event]) -> Vec<(Seq, Author, &str)> {
    let said = events.iter().filter_map(|event| match &event.payload {
        EventPayload::MessageCommitted { author, text, .. } => {
            Some((event.seq, *author, text.as_str()))
        }
        _ => None,
    });
    said.collect()
}

/// The messages that this agent may know. The rule is the same as for its prompts (THK-03).
fn heard(session: &Session, events: &[Event], agent: AgentId) -> Vec<Seq> {
    let Some(seat) = session.seat(agent) else {
        return Vec::new();
    };
    let heard = events.iter().filter(|event| {
        matches!(
            seat.read(event),
            Reading::All(EventPayload::MessageCommitted { .. })
        )
    });
    heard.map(|event| event.seq).collect()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hobha_domain::{Avatar, Role, SessionKind, Settings, Thinking, Thought};
    use hobha_ingest::Reader;
    use hobha_store::NewAgent;
    use hobha_testkit::{MemoryStore, PretendModel};
    use hobha_tools::{Answer, GrantPolicy};
    use tokio::sync::watch;
    use uuid::Uuid;

    use super::*;

    fn id(number: u128) -> AgentId {
        AgentId(Uuid::from_u128(number))
    }

    fn setup() -> NewSession {
        let agent = |number: u128, name: &str| NewAgent {
            id: id(number),
            role: Role::Speaker,
            name: name.into(),
            avatar: Avatar::ALL[number as usize],
            system_prompt: String::new(),
            provider: None,
            model: "mock".into(),
            thinking: Thinking::Usual,
            reads_at_most: None,
            grants: hobha_domain::Grants::new(),
        };
        NewSession {
            id: SessionId(Uuid::new_v4()),
            kind: SessionKind::Conversation,
            parent: None,
            topic: "Tea".into(),
            terms: String::new(),
            user_name: Some("Kim".into()),
            settings: Settings::default(),
            agents: vec![agent(1, "Sam"), agent(2, "Riya"), agent(3, "Tom")],
            documents: Vec::new(),
            at: Utc::now(),
        }
    }

    /// The events of a conversation, numbered from the first one on.
    fn events(setup: &NewSession, more: Vec<EventPayload>) -> Vec<Event> {
        let mut events = vec![setup.first_event()];
        for payload in more {
            let last = events.last().unwrap();
            events.push(Event {
                seq: last.seq.next(),
                payload,
                ..last.clone()
            });
        }
        events
    }

    fn says(author: Author, text: &str) -> EventPayload {
        EventPayload::MessageCommitted {
            author,
            to: None,
            replying_to: None,
            text: text.into(),
            cut_off: false,
            sources: Vec::new(),
        }
    }

    /// Starts Sam's turn, in which Sam thinks and says something.
    fn conversation() -> Vec<EventPayload> {
        let turn = Seq(3);
        vec![
            EventPayload::SessionStarted {},
            EventPayload::TurnStarted {
                agent: id(1),
                tools: Vec::new(),
            },
            EventPayload::ThoughtRecorded {
                agent: id(1),
                turn,
                thought: Thought::Raw("The marzipan is a secret.".into()),
            },
            says(Author::Agent(id(1)), "Oolong is my favourite."),
            says(Author::User, "I like black tea, and a cat."),
        ]
    }

    async fn recall(model: PretendModel, words: &str) -> String {
        let setup = setup();
        let store = Arc::new(MemoryStore::default());
        store.create(&setup).await.unwrap();
        let events = events(&setup, conversation());
        store.append(&events[1..]).await.unwrap();
        let reader = Arc::new(Reader::new("none".into()));
        let library = Arc::new(Library::new(store.clone(), reader, Arc::new(model)));
        let (_open, closing) = watch::channel(false);
        tokio::spawn(library.clone().read_along(closing));
        let tool = Recall::new(store, library, &setup, id(2));
        let mut answers = Vec::new();
        // The second time, everything is saved already.
        for _ in 0..2 {
            let mut policy = GrantPolicy::default();
            policy.set(2, RECALL, Mode::Allow);
            let answer = policy.check(&2, RECALL, json!({ "search": words }));
            let Answer::Granted(granted) = answer else {
                panic!("it is allowed")
            };
            answers.push(tool.call(granted).await.unwrap().text);
        }
        assert_eq!(answers[0], answers[1]);
        answers.remove(0)
    }

    #[tokio::test]
    async fn tool_01_recall_finds_who_said_something() {
        let found = recall(PretendModel::default(), "What was said about oolong?").await;
        assert_eq!(found, "Sam, message 1 of 2:\nOolong is my favourite.");
        let found = recall(PretendModel::default(), "black").await;
        assert_eq!(found, "Kim, message 2 of 2:\nI like black tea, and a cat.");
    }

    /// Riya looks for something that Sam only thought.
    #[tokio::test]
    async fn thk_03_recall_never_finds_a_thought() {
        let found = recall(PretendModel::default(), "marzipan secret").await;
        assert_eq!(found, "Nobody has said anything about that.");
        let found = recall(PretendModel::here(), "marzipan secret").await;
        assert!(!found.contains("marzipan"), "{found}");
    }

    /// ELM-04: whoever was shot does not know what was said later.
    #[test]
    fn elm_04_an_eliminated_agent_heard_nothing_more() {
        let setup = setup();
        let mut all = conversation();
        all.push(EventPayload::ShotFired {
            shooter: id(1),
            target: id(3),
            reason: "He took the last biscuit.".into(),
        });
        all.push(says(Author::User, "Tom is gone."));
        let events = events(&setup, all);
        let session = Session::replay(&events).unwrap();
        assert_eq!(heard(&session, &events, id(3)), [Seq(5), Seq(6)]);
        assert_eq!(heard(&session, &events, id(2)), [Seq(5), Seq(6), Seq(8)]);
        assert!(heard(&session, &events, id(9)).is_empty());
    }

    /// Until then everything is in the prompt anyway.
    #[test]
    fn tool_01_recall_is_of_use_when_something_is_gone() {
        let setup = setup();
        let mut all = conversation();
        assert!(!something_is_gone(&events(&setup, all.clone())));
        all.push(EventPayload::SummaryCreated {
            up_to: Seq(5),
            text: "Tea.".into(),
        });
        assert!(something_is_gone(&events(&setup, all)));
    }
}
