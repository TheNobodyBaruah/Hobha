//! A small conversation with mock models. Tokio's time is paused in these tests: it jumps ahead
//! whenever everybody is waiting, so an hour passes at once and every run is the same.
#![allow(dead_code)] // each test file uses only some of them

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use hobha_domain::*;
use hobha_llm::{ChatProvider, ProviderError, ToolCall, Usage};
use hobha_orchestrator::{
    Chair, Connect, Conversation, LIVE_UPDATES, Live, Parts, Providers, Sound, Tools, Voices,
    create,
};
use hobha_store::{EventStore, NewAgent, NewSession, ToolRow};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use hobha_tools::{About, Granted, Mode, Output, Tool, ToolError, Toolbox};
use hobha_voice::{Speech, Spent, VoiceProblem};
use serde_json::{Value, json};
use tokio::sync::{broadcast, oneshot};
use tokio::time::{Instant, sleep, timeout};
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
    pub heard: Arc<Heard>,
    pub voices: Arc<PretendVoices>,
}

/// The provider of the model that the user has chosen for summaries.
pub const WRITER: Uuid = Uuid::from_u128(77);

/// The agents' models, and one more that writes the summaries.
pub struct Models {
    pub agents: Providers,
    pub writer: Option<MockProvider>,
}

#[async_trait]
impl Connect for Models {
    async fn connect(&self, _: &NewSession) -> Providers {
        self.agents.clone()
    }

    async fn provider(&self, id: Uuid) -> Option<Arc<dyn ChatProvider>> {
        assert_eq!(id, WRITER);
        Some(Arc::new(self.writer.clone()?))
    }
}

/// What would be heard, instead of a sound device.
#[derive(Default)]
pub struct Heard {
    noises: Mutex<Vec<(Instant, Noise)>>,
    /// Another conversation speaks, so this one may not.
    pub taken: AtomicBool,
    /// The sound device never says that a voice has begun.
    pub hangs: AtomicBool,
    waiting: Mutex<Vec<oneshot::Sender<()>>>,
    /// When another conversation was first allowed to speak.
    pub free_since: Mutex<Option<Instant>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Noise {
    Shot(Author, AgentId),
    /// The agent in this seat speaks for so many seconds.
    Voice(usize, u64),
    /// Everything of this conversation is silent.
    Silence(SessionId),
}

impl Heard {
    /// With the whole seconds since the first one.
    pub fn all(&self) -> Vec<(u64, Noise)> {
        let heard = self.noises.lock().unwrap();
        let since = |at: Instant| (at - heard[0].0).as_secs();
        heard.iter().map(|(at, one)| (since(*at), *one)).collect()
    }

    fn add(&self, one: Noise) {
        self.noises.lock().unwrap().push((Instant::now(), one));
    }

    /// How long it was silent between one voice and the next.
    pub fn silences(&self) -> Vec<Duration> {
        let mut silent_since = None;
        let mut silences = Vec::new();
        for (at, noise) in &*self.noises.lock().unwrap() {
            if let Noise::Voice(_, lasts) = noise {
                silences.extend(silent_since.map(|since| *at - since));
                silent_since = Some(*at + seconds(*lasts));
            }
        }
        silences
    }

    /// Which seat spoke, and for how long. Nobody may begin while somebody still speaks (RUN-03).
    pub fn voices(&self) -> Vec<(usize, u64)> {
        let mut busy_until = None;
        let mut voices = Vec::new();
        for (at, noise) in &*self.noises.lock().unwrap() {
            match noise {
                Noise::Voice(seat, lasts) => {
                    let talks_over = busy_until.is_some_and(|until| *at < until);
                    assert!(!talks_over, "two voices at once: {voices:?}, {noise:?}");
                    busy_until = Some(*at + seconds(*lasts));
                    voices.push((*seat, *lasts));
                }
                Noise::Silence(_) => busy_until = None,
                Noise::Shot(..) => {
                    let still_speaks = busy_until.is_some_and(|until| *at < until);
                    assert!(!still_speaks, "a shot while somebody speaks");
                }
            }
        }
        voices
    }
}

impl Sound for Heard {
    fn shot(&self, _: &NewSession, shooter: Author, target: AgentId) {
        self.add(Noise::Shot(shooter, target));
    }

    fn say(&self, chair: Chair, sound: Vec<f32>) -> oneshot::Receiver<()> {
        let (tell, told) = oneshot::channel();
        let lasts = sound.len() / hobha_voice::RATE;
        self.add(Noise::Voice(chair.number, lasts as u64));
        if self.hangs.load(Ordering::Relaxed) {
            self.waiting.lock().unwrap().push(tell);
        } else {
            tell.send(()).unwrap();
        }
        told
    }

    fn may_speak(&self, _: SessionId) -> bool {
        !self.taken.load(Ordering::Relaxed)
    }

    fn has_spoken(&self, _: SessionId) {
        let mut free = self.free_since.lock().unwrap();
        free.get_or_insert_with(Instant::now);
    }

    fn silence(&self, id: SessionId) {
        self.add(Noise::Silence(id));
    }
}

/// Each word takes a second to say, and nothing else takes any time.
#[derive(Default)]
pub struct PretendVoices {
    pub missing: AtomicBool,
    pub broken: AtomicBool,
    /// How long it takes until a text has become sound.
    pub takes: Mutex<Duration>,
    pub said: Mutex<Vec<String>>,
    /// Google's limit is reached, so only its voices fail.
    pub limit: AtomicBool,
}

/// What each sentence of a pretended voice from Google costs.
pub const SENTENCE: u64 = 3;

#[async_trait]
impl Voices for PretendVoices {
    fn can_speak(&self, voice: Voice) -> bool {
        !voice.is_local() || !self.missing.load(Ordering::Relaxed)
    }

    async fn speak(&self, text: &str, voice: Voice) -> Result<Speech, VoiceProblem> {
        self.said.lock().unwrap().push(text.into());
        let takes = *self.takes.lock().unwrap();
        sleep(takes).await;
        if self.broken.load(Ordering::Relaxed) {
            return Err(VoiceProblem {
                message: "It is broken.",
                details: "a test wanted it".into(),
                try_again: true,
            });
        }
        if !voice.is_local() && self.limit.load(Ordering::Relaxed) {
            return Err(VoiceProblem {
                message: "The limit is reached.",
                details: "a test wanted it".into(),
                try_again: false,
            });
        }
        let spent = Spent {
            model: "voice",
            usage: Usage {
                input_tokens: 1,
                output_tokens: 2,
                cost_micros: Some(SENTENCE),
                ..Usage::default()
            },
        };
        let words = text.split_whitespace();
        let (unspoken, spoken): (Vec<&str>, Vec<&str>) = words.partition(|word| !word.is_ascii());
        Ok(Speech {
            sound: vec![0.1; spoken.len() * hobha_voice::RATE],
            unspoken: unspoken.into_iter().map(String::from).collect(),
            spent: (!voice.is_local()).then_some(spent),
        })
    }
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

/// It asks for one tool, and says nothing.
pub fn asks_for(tool: &str, input: Value) -> MockReply {
    let call = ToolCall {
        id: format!("call-{input}"),
        name: tool.into(),
        input,
    };
    MockReply {
        calls: vec![call],
        ..MockReply::default()
    }
}

/// A tool that does nothing but say what it was told to.
#[derive(Clone)]
pub struct PretendTool {
    about: About,
    gives: Result<String, ToolError>,
    takes: Duration,
    /// What it was called with, each time.
    pub used: Arc<Mutex<Vec<Value>>>,
    /// Somebody else holds this while it works.
    pub running: Arc<()>,
}

impl PretendTool {
    pub fn new(name: &str) -> PretendTool {
        PretendTool {
            about: About {
                name: name.into(),
                description: format!("Pretends to be {name}."),
                input: json!({ "type": "object" }),
                dangerous: false,
                usual: Mode::Ask,
                time_limit: seconds(30),
            },
            gives: Ok("Done.".into()),
            takes: Duration::ZERO,
            used: Arc::default(),
            running: Arc::default(),
        }
    }

    pub fn gives(mut self, text: &str) -> PretendTool {
        self.gives = Ok(text.into());
        self
    }

    pub fn fails(mut self, error: ToolError) -> PretendTool {
        self.gives = Err(error);
        self
    }

    pub fn takes(mut self, time: Duration) -> PretendTool {
        self.takes = time;
        self
    }
}

#[async_trait]
impl Tool for PretendTool {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let _running = self.running.clone();
        self.used.lock().unwrap().push(granted.input(self)?);
        sleep(self.takes).await;
        self.gives.clone().map(Output::text)
    }
}

pub struct Pretend(pub Vec<PretendTool>);

#[async_trait]
impl Tools for Pretend {
    fn known(&self) -> Vec<About> {
        self.0.iter().map(|tool| tool.about.clone()).collect()
    }

    async fn toolbox(&self, _: &NewSession, _: AgentId) -> Toolbox {
        let tools = self.0.iter().cloned();
        Toolbox::new(tools.map(|tool| Arc::new(tool) as Arc<dyn Tool>).collect())
    }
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
        voice: Avatar::ALL[n].usual_voice(),
        grants: Grants::new(),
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
        Table::with_mocks_and_tools(settings, mocks, Vec::new(), &[]).await
    }

    /// Each grant is for the agent with this number.
    pub async fn with_tools(
        settings: Settings,
        scripts: Vec<Vec<MockReply>>,
        tools: Vec<PretendTool>,
        grants: &[(usize, &str, GrantMode)],
    ) -> Table {
        let mocks = scripts.into_iter().map(MockProvider::new).collect();
        Table::with_mocks_and_tools(settings, mocks, tools, grants).await
    }

    pub async fn with_mocks_and_tools(
        settings: Settings,
        mocks: Vec<MockProvider>,
        tools: Vec<PretendTool>,
        grants: &[(usize, &str, GrantMode)],
    ) -> Table {
        let store = Arc::new(MemoryStore::default());
        let rows = tools.iter().map(|tool| ToolRow {
            name: tool.about.name.clone(),
            description: tool.about.description.clone(),
            input: tool.about.input.clone(),
            dangerous: tool.about.dangerous,
        });
        store.save_tools(&rows.collect::<Vec<_>>()).await.unwrap();
        let mut new = setup(1, mocks.len(), settings);
        for (agent, tool, mode) in grants {
            new.agents[*agent].grants.insert((*tool).into(), *mode);
        }
        Table::of(store, new, mocks, tools).await
    }

    /// Each agent has the voice with its number.
    pub async fn with_voices(
        settings: Settings,
        mocks: Vec<MockProvider>,
        voices: &[Voice],
    ) -> Table {
        let mut new = setup(1, mocks.len(), settings);
        for (agent, voice) in new.agents.iter_mut().zip(voices) {
            agent.voice = *voice;
        }
        Table::of(Arc::default(), new, mocks, Vec::new()).await
    }

    async fn of(
        store: Arc<MemoryStore>,
        new: NewSession,
        mocks: Vec<MockProvider>,
        tools: Vec<PretendTool>,
    ) -> Table {
        create(&*store, &new).await.unwrap();
        let clock = Arc::new(TestClock::new());
        let heard = Arc::new(Heard::default());
        let voices = Arc::new(PretendVoices::default());
        let talk = Conversation::open_on(
            broadcast::channel(LIVE_UPDATES).0,
            Parts {
                tools: Arc::new(Pretend(tools)),
                sound: heard.clone(),
                voices: voices.clone(),
                ..Parts::new(store.clone(), clock.clone(), Arc::new(providers(&mocks)))
            },
            new.id,
        );
        let talk = talk.await.unwrap();
        Table {
            id: new.id,
            store,
            clock,
            mocks,
            talk,
            heard,
            voices,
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
                EventPayload::TurnStarted { agent, .. } => {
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
