//! A small conversation with mock models. Tokio's time is paused in these tests: it jumps ahead
//! whenever everybody is waiting, so an hour passes at once and every run is the same.
#![allow(dead_code)] // each test file uses only some of them

use std::sync::Arc;
use std::time::Duration;

use hobha_domain::*;
use hobha_llm::ProviderError;
use hobha_orchestrator::{Conversation, Live, Providers, create};
use hobha_store::{EventStore, NewAgent, NewSession};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

pub const NAMES: [&str; 4] = ["Sam", "Riya", "Tom", "Mei"];

pub fn agent(number: usize) -> AgentId {
    AgentId(Uuid::from_u128(number as u128 + 1))
}

pub fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

pub struct Table {
    pub id: SessionId,
    pub store: Arc<MemoryStore>,
    pub clock: Arc<TestClock>,
    /// One for each agent.
    pub mocks: Vec<MockProvider>,
    pub talk: Conversation,
}

/// Every word takes a second, so a mock reply takes three.
pub fn slowly(text: &str) -> MockReply {
    MockReply {
        word_time: seconds(1),
        ..MockReply::says(text)
    }
}

pub fn hangs(text: &str) -> MockReply {
    MockReply {
        hangs: true,
        ..slowly(text)
    }
}

pub fn busy() -> MockReply {
    MockReply::fails(ProviderError::Unavailable("busy".into()))
}

pub fn no_key() -> MockReply {
    MockReply::fails(ProviderError::KeyRefused)
}

/// The same reply, many times.
pub fn always(reply: &MockReply) -> Vec<MockReply> {
    vec![reply.clone(); 1000]
}

pub fn setup(number: u128, agents: usize, settings: Settings) -> NewSession {
    let agents = (0..agents).map(|n| NewAgent {
        id: AgentId(Uuid::from_u128((number - 1) * 100 + n as u128 + 1)),
        role: Role::Speaker,
        name: NAMES[n].into(),
        avatar: Avatar::ALL[n],
        system_prompt: format!("You are {}.", NAMES[n]),
        provider: None,
        model: "mock".into(),
        thinking: Thinking::Usual,
        reads_at_most: None,
    });
    NewSession {
        id: SessionId(Uuid::from_u128(1000 + number)),
        kind: SessionKind::Conversation,
        parent: None,
        topic: "Tea or coffee?".into(),
        terms: String::new(),
        user_name: None,
        settings,
        agents: agents.collect(),
        documents: Vec::new(),
        at: TestClock::START,
    }
}

pub fn settings(user_takes_part: bool) -> Settings {
    Settings {
        user_takes_part,
        ..Settings::default()
    }
}

impl Table {
    /// One agent for each script. An agent with nothing left in its script answers at once.
    pub async fn draft(settings: Settings, scripts: Vec<Vec<MockReply>>) -> Table {
        let mocks = scripts.into_iter().map(MockProvider::new);
        Table::with_mocks(settings, mocks.collect()).await
    }

    pub async fn with_mocks(settings: Settings, mocks: Vec<MockProvider>) -> Table {
        let store = Arc::new(MemoryStore::default());
        let new = setup(1, mocks.len(), settings);
        create(&*store, &new).await.unwrap();
        let clock = Arc::new(TestClock::new());
        let providers = Arc::new(providers(&mocks));
        let talk = Conversation::open(store.clone(), clock.clone(), providers, new.id)
            .await
            .unwrap();
        Table {
            id: new.id,
            store,
            clock,
            mocks,
            talk,
        }
    }

    pub async fn running(settings: Settings, scripts: Vec<Vec<MockReply>>) -> Table {
        let table = Table::draft(settings, scripts).await;
        table.talk.start().await.unwrap();
        table
    }

    pub async fn events(&self) -> Vec<Event> {
        self.store.events(self.id).await.unwrap()
    }

    pub async fn status(&self) -> SessionStatus {
        self.store.session(self.id).await.unwrap().status
    }

    /// Who said what, such as "Sam: Tea." A message that was cut off ends with "--".
    pub async fn thread(&self) -> Vec<String> {
        let events = self.events().await;
        events.iter().filter_map(line).collect()
    }

    /// Waits until the conversation has ended, and checks that its record is complete.
    pub async fn ended(&self) -> EndReason {
        timeout(seconds(100_000), self.talk.closed())
            .await
            .expect("it should end");
        self.check().await;
        let session = self.store.session(self.id).await.unwrap();
        assert_eq!(session.status, SessionStatus::Ended);
        assert_eq!(self.open_requests(), 0);
        session.end_reason.unwrap()
    }

    /// True for every conversation at any moment when nobody is speaking: the saved state matches
    /// the events, and every turn was closed exactly once, by its own agent.
    pub async fn check(&self) {
        let events = self.events().await;
        let session = self.store.session(self.id).await.unwrap();
        assert_eq!(Session::replay(&events).unwrap(), session);
        let mut open = None;
        for event in &events {
            match &event.payload {
                EventPayload::TurnStarted { agent } => {
                    assert_eq!(open.replace(*agent), None, "two turns at once");
                }
                EventPayload::TurnCancelled { agent, .. }
                | EventPayload::MessageCommitted {
                    author: Author::Agent(agent),
                    ..
                } => assert_eq!(open.take(), Some(*agent)),
                _ => {}
            }
        }
        assert_eq!(open, None, "a turn was never closed");
    }

    pub fn open_requests(&self) -> usize {
        self.mocks.iter().map(MockProvider::open_requests).sum()
    }

    /// The seconds since the clock began, when the last event was saved.
    pub async fn last_event_at(&self) -> i64 {
        let last = self.events().await.last().unwrap().at;
        (last - TestClock::START).num_seconds()
    }
}

pub fn providers(mocks: &[MockProvider]) -> Providers {
    let mut providers = Providers::new();
    for (n, mock) in mocks.iter().enumerate() {
        providers.insert(agent(n), Arc::new(mock.clone()));
    }
    providers
}

pub fn line(event: &Event) -> Option<String> {
    let EventPayload::MessageCommitted {
        author,
        text,
        cut_off,
        ..
    } = &event.payload
    else {
        return None;
    };
    let author = match author {
        Author::User => "User",
        Author::Agent(id) => NAMES[id.0.as_u128() as usize - 1],
    };
    let end = if *cut_off { "--" } else { "" };
    Some(format!("{author}: {text}{end}"))
}

/// Lets this much time pass, and everything that happens in it.
pub async fn pass(time: Duration) {
    sleep(time).await;
}

pub fn drain(watcher: &mut tokio::sync::broadcast::Receiver<Live>) -> Vec<Live> {
    let mut seen = Vec::new();
    while let Ok(live) = watcher.try_recv() {
        seen.push(live);
    }
    seen
}
