//! `recall`: an agent looks for what was said in its own conversation (TOOL-01).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hobha_context::Before;
use hobha_domain::{
    AgentId, Author, Event, EventPayload, Reading, Seq, Session, SessionId, was_told_the_rest,
};
use hobha_orchestrator::read_before;
use hobha_store::{EventStore, NewSession, Parent, StoreError};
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
    /// For an after-talk: the conversation before it.
    parent: Option<Parent>,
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
        Recall {
            about: Recall::describe(),
            store,
            library,
            session: setup.id,
            agent,
            parent: setup.parent,
            names: names(setup),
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
        let own = heard(&session, &events, self.agent);
        let mut answers = Vec::new();
        if let Some(parent) = self.parent {
            let before = read_before(&*self.store, parent).await?;
            // Looked at anew each time, because the user can let it read the rest at any moment (AFT-06).
            let heard = heard_before(&before, was_told_the_rest(&events));
            let place = Place {
                session: parent.session,
                label: "In the conversation, ",
                names: names(&before.setup),
            };
            answers = self.find(&place, &before.events, &heard, words).await?;
        }
        let place = Place {
            session: self.session,
            label: if self.parent.is_some() {
                "In this talk, "
            } else {
                ""
            },
            names: self.names.clone(),
        };
        answers.extend(self.find(&place, &events, &own, words).await?);
        if answers.is_empty() {
            return Ok("Nobody has said anything about that.".into());
        }
        Ok(answers.join("\n\n"))
    }

    async fn find(
        &self,
        place: &Place,
        events: &[Event],
        heard: &[Seq],
        words: &str,
    ) -> Result<Vec<String>, StoreError> {
        let mut said = messages(events);
        let texts: Vec<(Seq, String)> = said
            .iter()
            .map(|(seq, _, text)| (*seq, (*text).to_owned()))
            .collect();
        let found = self.library.recall(place.session, &texts, heard, words);
        // How many there are would tell an agent that was shot how long the others went on.
        said.retain(|(seq, _, _)| heard.contains(seq));
        let mut answers = Vec::new();
        for piece in found.await? {
            let at = said.iter().position(|(seq, _, _)| *seq == piece.message);
            let Some(at) = at else { continue };
            let who = self.name(place, said[at].1);
            let (label, number, all) = (place.label, at + 1, said.len());
            let text = piece.text;
            answers.push(format!("{label}{who}, message {number} of {all}:\n{text}"));
        }
        Ok(answers)
    }

    fn name<'a>(&'a self, place: &'a Place, author: Author) -> &'a str {
        match author {
            Author::User => &self.user_name,
            Author::Agent(id) => {
                let known = place.names.iter().find(|(agent, _)| *agent == id);
                known.map_or("Somebody", |(_, name)| name)
            }
        }
    }
}

/// Where something was said.
struct Place {
    session: SessionId,
    label: &'static str,
    names: Vec<(AgentId, String)>,
}

fn names(setup: &NewSession) -> Vec<(AgentId, String)> {
    let agents = setup.agents.iter();
    agents.map(|agent| (agent.id, agent.name.clone())).collect()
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

/// The same for the agent of an after-talk, about the conversation before it (AFT-02, AFT-06).
fn heard_before(before: &Before, told_the_rest: bool) -> Vec<Seq> {
    let Some(seat) = before.seat() else {
        return Vec::new();
    };
    let is_message =
        |reading| matches!(reading, Reading::All(EventPayload::MessageCommitted { .. }));
    let heard = before.events.iter().filter(|event| {
        is_message(seat.read(event)) || (told_the_rest && is_message(seat.read_the_rest(event)))
    });
    heard.map(|event| event.seq).collect()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hobha_domain::{Avatar, Role, SessionKind, Settings, Thinking, Thought, Voice};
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
            voice: Voice::Heart,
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
            spoken_ms: 0,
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
        ask(store, model, &setup, id(2), words).await
    }

    async fn ask(
        store: Arc<MemoryStore>,
        model: PretendModel,
        setup: &NewSession,
        agent: AgentId,
        words: &str,
    ) -> String {
        let reader = Arc::new(Reader::new("none".into()));
        let library = Arc::new(Library::new(store.clone(), reader, Arc::new(model)));
        let (_open, closing) = watch::channel(false);
        tokio::spawn(library.clone().read_along(closing));
        let tool = Recall::new(store, library, setup, agent);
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
            shooter: Author::Agent(id(1)),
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

    /// Tom was shot, and is asked about it afterwards. He must not even learn how much was said after that.
    #[tokio::test]
    async fn aft_02_recall_finds_only_what_the_agent_knew() {
        let store = Arc::new(MemoryStore::default());
        let setup = setup();
        store.create(&setup).await.unwrap();
        let mut all = conversation();
        all.push(EventPayload::ShotFired {
            shooter: Author::Agent(id(1)),
            target: id(3),
            reason: "He took the last biscuit.".into(),
        });
        all.push(says(Author::User, "Oolong was never in the biscuit tin."));
        let reason = hobha_domain::EndReason::UserStopped;
        all.push(EventPayload::SessionEnding { reason });
        all.push(EventPayload::SessionEnded {});
        store.append(&events(&setup, all)[1..]).await.unwrap();

        let parent = Parent {
            session: setup.id,
            agent: id(3),
        };
        let ids = (SessionId(Uuid::new_v4()), id(30));
        let at = setup.at;
        hobha_orchestrator::create_aftertalk(&*store, parent, ids, at)
            .await
            .unwrap();
        let talk = store.setup(ids.0).await.unwrap();
        let said = vec![says(Author::User, "Tell me about oolong.")];
        store.append(&events(&talk, said)[1..]).await.unwrap();
        for model in [PretendModel::default(), PretendModel::here()] {
            let found = ask(store.clone(), model, &talk, id(30), "oolong biscuit").await;
            assert!(!found.contains("biscuit"), "{found}");
            assert!(
                found.contains("In the conversation, Sam, message 1 of 2:\nOolong is my"),
                "{found}"
            );
            assert!(
                found.contains("In this talk, Kim, message 1 of 1:\nTell me"),
                "{found}"
            );
        }

        // Then the user lets him read the rest.
        let said = store.events(ids.0).await.unwrap();
        let last = said.last().unwrap().clone();
        let told = Event {
            seq: last.seq.next(),
            payload: EventPayload::ToldTheRest {},
            ..last
        };
        store.append(&[told]).await.unwrap();
        let found = ask(store, PretendModel::default(), &talk, id(30), "biscuit").await;
        assert_eq!(
            found,
            "In the conversation, Kim, message 3 of 3:\nOolong was never in the biscuit tin."
        );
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
