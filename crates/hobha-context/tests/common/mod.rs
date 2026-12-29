//! A conversation of three agents, seen by Sam.
#![allow(dead_code)]

use chrono::DateTime;
use hobha_context::*;
use hobha_domain::*;
use hobha_llm::{ChatMessage, ChatRole, ToolSpec, Window};
use hobha_store::{NewAgent, NewSession};
use serde_json::json;
use uuid::Uuid;

pub const SAM: AgentId = AgentId(Uuid::from_u128(1));
pub const RIYA: AgentId = AgentId(Uuid::from_u128(2));
pub const TOM: AgentId = AgentId(Uuid::from_u128(3));

/// How every prompt for Sam ends.
pub const YOUR_TURN: &str = "[It is your turn, Sam. Two or three sentences.]";

pub struct Table {
    pub setup: NewSession,
    pub session: Session,
    pub events: Vec<Event>,
    /// How much each agent reads.
    pub budget: Budget,
    pub files: Vec<Place>,
    /// Are the files searched, instead of being shown whole?
    pub searched: bool,
    /// What every agent may use.
    pub tools: Vec<ToolSpec>,
    /// The conversation before this one, if this is an after-talk.
    pub before: Option<Before>,
}

pub fn tool(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: format!("Does {name}."),
        input: json!({ "type": "object" }),
    }
}

impl Table {
    pub fn new() -> Table {
        let agents = [
            (SAM, "Sam", Avatar::Emberling),
            (RIYA, "Riya", Avatar::Dewdrop),
            (TOM, "Tom", Avatar::Starlet),
        ];
        let agents = agents.map(|(id, name, avatar)| NewAgent {
            id,
            role: Role::Speaker,
            name: name.into(),
            avatar,
            system_prompt: format!("  You are {name}'s biggest fan.\n"),
            provider: None,
            model: "mock".into(),
            thinking: Thinking::Usual,
            reads_at_most: None,
            voice: avatar.usual_voice(),
            grants: Grants::new(),
        });
        let setup = NewSession {
            id: SessionId(Uuid::from_u128(100)),
            kind: SessionKind::Conversation,
            parent: None,
            topic: "Tea or coffee?".into(),
            terms: "Be kind.".into(),
            user_name: None,
            settings: Settings::default(),
            agents: agents.into(),
            documents: Vec::new(),
            at: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        };
        let events = vec![setup.first_event()];
        let mut table = Table {
            session: Session::replay(&events).unwrap(),
            setup,
            events,
            budget: Budget::new(None, Window::known(200_000)),
            files: Vec::new(),
            searched: false,
            tools: Vec::new(),
            before: None,
        };
        table.add(EventPayload::SessionStarted {});
        table
    }

    pub fn add(&mut self, payload: EventPayload) {
        let event = Event {
            session: self.setup.id,
            seq: self.session.last_seq.next(),
            at: self.setup.at,
            payload,
        };
        self.session.apply(&event).unwrap();
        self.events.push(event);
    }

    pub fn says(&mut self, author: Author, to: Option<AgentId>, text: &str) {
        self.add(EventPayload::MessageCommitted {
            author,
            text: text.into(),
            to,
            replying_to: None,
            spoken_ms: 0,
            cut_off: false,
            sources: Vec::new(),
        });
    }

    pub fn prompt(&self, agent: AgentId) -> Vec<ChatMessage> {
        self.prompt_with(agent, self.files())
    }

    pub fn files(&self) -> Files<'_> {
        match self.searched {
            true => Files::Found(&self.files),
            false if self.files.is_empty() => Files::None,
            false => Files::Whole(&self.files),
        }
    }

    pub fn prompt_with(&self, agent: AgentId, files: Files) -> Vec<ChatMessage> {
        let prompt = build_prompt(&self.story(), agent, self.budget, files, self.offer()).messages;
        assert!(size(&prompt) <= self.budget.prompt(), "{}", size(&prompt));
        prompt
    }

    pub fn story(&self) -> Story<'_> {
        Story {
            setup: &self.setup,
            session: &self.session,
            events: &self.events,
            before: self.before.as_ref(),
        }
    }

    pub fn offer(&self) -> Offer<'_> {
        Offer {
            tools: &self.tools,
            without_results: false,
        }
    }

    pub fn has_files(&mut self, files: &[(&str, Option<u32>, &str)], searched: bool) {
        self.setup.documents = vec![Uuid::from_u128(7)];
        self.searched = searched;
        self.files = (1..)
            .zip(files)
            .map(|(number, &(name, page, text))| Place {
                source: Source {
                    number,
                    name: name.into(),
                    page,
                },
                text: text.into(),
            })
            .collect();
    }

    /// The next step of a summary for Sam.
    pub fn next_summary(&self) -> Option<SummaryTask> {
        self.next_summary_for(SAM)
    }

    pub fn next_summary_for(&self, agent: AgentId) -> Option<SummaryTask> {
        let all = (self.budget, self.budget, self.budget);
        let task = next_summary(&self.story(), agent, all, self.files(), &self.tools)?;
        assert!(size(&task.messages) <= self.budget.prompt());
        Some(task)
    }

    /// Lets a pretended model write as many steps as are needed.
    pub fn is_summarised(&mut self, text: &str) -> usize {
        let mut steps = 0;
        while let Some(task) = self.next_summary() {
            let new = format!("{text} Up to {}.", task.up_to.0); // a repeated one is of no use
            let text = task.read(&new).unwrap();
            self.add(EventPayload::SummaryCreated {
                up_to: task.up_to,
                text,
            });
            steps += 1;
            assert!(steps < 100, "it never ends");
        }
        steps
    }

    /// Everything the agent is shown, as one text, and also what is sent back to its model.
    pub fn all_text(&self, agent: AgentId) -> String {
        let prompt = self.prompt(agent).into_iter();
        let texts: Vec<_> = prompt
            .map(|message| match message.reasoning {
                Some(ref data) => format!("{}\n{data}", message.whole()),
                None => message.whole(),
            })
            .collect();
        texts.join("\n")
    }

    pub fn starts(&mut self, agent: AgentId) {
        let tools = self.tools.iter().map(|tool| tool.name.clone()).collect();
        self.add(EventPayload::TurnStarted { agent, tools });
    }

    pub fn changes(&mut self, setting: Setting) {
        self.add(EventPayload::SettingChanged(setting));
    }

    pub fn thinks(&mut self, agent: AgentId, thought: Thought) {
        let turn = self.session.last_seq;
        self.add(EventPayload::ThoughtRecorded {
            agent,
            turn,
            thought,
        });
    }

    /// A turn of Sam's, with what happens while his model answers. Checks that whatever his model had been
    /// sent stays as it was, with its answer after it.
    pub fn sam_says(&mut self, text: &str, meanwhile: Vec<EventPayload>) {
        self.starts(SAM);
        let mut expected = self.prompt(SAM);
        for payload in meanwhile {
            self.add(payload);
        }
        let data = json!({ "signature": text });
        self.thinks(SAM, Thought::ProviderData(data.clone()));
        self.says(Author::Agent(SAM), None, text);
        expected.push(ChatMessage {
            reasoning: Some(data),
            ..ChatMessage::new(ChatRole::Assistant, text)
        });
        assert_eq!(self.prompt(SAM)[..expected.len()], expected);
    }
}
