use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hobha_context::{Place, reading_limit};
use hobha_domain::{
    AgentId, Author, Control, Event, GrantMode, Grants, Role, Seq, SessionId, SessionKind,
    SessionStatus, Setting, Settings, SetupRefused, TimeLimit, UNFINISHED, Voice, check_agent_name,
    check_setup, interruption, model_name, one_line,
};
use hobha_llm::ChatProvider;
use hobha_store::{EventStore, NewAgent, NewSession, Parent, StoreError};
use hobha_tools::{About, Toolbox};
use hobha_voice::{Speech, VoiceProblem};
use tokio::sync::{broadcast, mpsc, oneshot};
use uuid::Uuid;

use crate::actor::{Actor, Command, Request};
use crate::log::{Log, read_before};
use crate::{Clock, Live, Refused};

/// How to reach each agent's model.
pub type Providers = HashMap<AgentId, Arc<dyn ChatProvider>>;

/// Finds out how to reach the models. It is asked again at every start and resume, so a key that was
/// added or changed meanwhile is used.
#[async_trait]
pub trait Connect: Send + Sync {
    /// An agent whose model cannot be reached is left out.
    async fn connect(&self, setup: &NewSession) -> Providers;

    /// One of the saved providers, for the model that the user chose for summaries. `None` if it cannot be
    /// reached.
    async fn provider(&self, id: Uuid) -> Option<Arc<dyn ChatProvider>>;
}

/// The files of a conversation (CTX-01). A file that cannot be read now is left out.
#[async_trait]
pub trait Files: Send + Sync {
    /// Everything in them, or `None` if that is more than about this many tokens.
    async fn whole(&self, documents: &[Uuid], most: u64) -> Option<Vec<Place>>;

    /// The places that fit best to `question`, the best first.
    async fn find(&self, documents: &[Uuid], question: &str) -> Vec<Place>;
}

/// For conversations without files.
pub struct NoFiles;

#[async_trait]
impl Files for NoFiles {
    async fn whole(&self, _: &[Uuid], _: u64) -> Option<Vec<Place>> {
        Some(Vec::new())
    }

    async fn find(&self, _: &[Uuid], _: &str) -> Vec<Place> {
        Vec::new()
    }
}

/// The tools that agents can be allowed to use (TOOL-01).
#[async_trait]
pub trait Tools: Send + Sync {
    /// All of them, for the user to choose from.
    fn known(&self) -> Vec<About>;

    /// Those that this agent could use in this conversation. They stay the same until it is resumed. Each agent
    /// has its own, because a tool may give one of them something that another must not know.
    async fn toolbox(&self, setup: &NewSession, agent: AgentId) -> Toolbox;

    /// Is there anything yet that the tool could be used for? Until then models are not told about it, because
    /// every tool costs tokens in each turn, and small models use whatever they see.
    fn has_a_use(&self, _tool: &str, _setup: &NewSession, _events: &[Event]) -> bool {
        true
    }
}

/// For conversations without tools.
pub struct WithoutTools;

#[async_trait]
impl Tools for WithoutTools {
    fn known(&self) -> Vec<About> {
        Vec::new()
    }

    async fn toolbox(&self, _: &NewSession, _: AgentId) -> Toolbox {
        Toolbox::default()
    }
}

/// Where an agent sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chair {
    pub session: SessionId,
    /// The first one is 0. Everybody keeps their chair, also those who are out.
    pub number: usize,
    /// How many chairs there are.
    pub of: usize,
}

/// What can be heard of a conversation (VOI-05, VOI-13). Nothing here waits, and nothing here can fail, because no
/// conversation may depend on a sound device (VOI-07).
pub trait Sound: Send + Sync {
    /// Somebody says this, with [`hobha_voice::RATE`] numbers for each second. The answer comes when it begins.
    fn say(&self, chair: Chair, sound: Vec<f32>) -> oneshot::Receiver<()>;

    /// Only one conversation speaks at a time (VOI-01). This one may from now on, unless another one does.
    fn may_speak(&self, id: SessionId) -> bool;

    /// Another conversation may speak now.
    fn has_spoken(&self, id: SessionId);

    /// The scene of a shot begins now (ELM-07).
    fn shot(&self, setup: &NewSession, shooter: Author, target: AgentId);

    /// Nothing more of this conversation is heard (VOI-10).
    fn silence(&self, id: SessionId);
}

/// For conversations that nobody hears.
pub struct WithoutSound;

impl Sound for WithoutSound {
    fn say(&self, _: Chair, _: Vec<f32>) -> oneshot::Receiver<()> {
        oneshot::channel().1 // without anybody at the other end, nobody waits for an answer
    }

    fn may_speak(&self, _: SessionId) -> bool {
        false
    }

    fn has_spoken(&self, _: SessionId) {}

    fn shot(&self, _: &NewSession, _: Author, _: AgentId) {}

    fn silence(&self, _: SessionId) {}
}

/// Turns words into sound (VOI-02).
#[async_trait]
pub trait Voices: Send + Sync {
    /// Is this one there? If not, its agent only writes. A cloud voice always is: if it cannot speak, the user is told why
    /// (VOI-07).
    fn can_speak(&self, voice: Voice) -> bool;

    async fn speak(&self, text: &str, voice: Voice) -> Result<Speech, VoiceProblem>;
}

/// For conversations that are only written.
pub struct WithoutVoices;

#[async_trait]
impl Voices for WithoutVoices {
    fn can_speak(&self, _: Voice) -> bool {
        false
    }

    async fn speak(&self, _: &str, _: Voice) -> Result<Speech, VoiceProblem> {
        Ok(Speech::default())
    }
}

/// Everything that a conversation works with. All conversations share the same parts.
#[derive(Clone)]
pub struct Parts {
    pub store: Arc<dyn EventStore>,
    pub clock: Arc<dyn Clock>,
    pub connect: Arc<dyn Connect>,
    pub files: Arc<dyn Files>,
    pub tools: Arc<dyn Tools>,
    pub sound: Arc<dyn Sound>,
    pub voices: Arc<dyn Voices>,
}

impl Parts {
    /// Without files, tools, sound and voices.
    pub fn new(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        connect: Arc<dyn Connect>,
    ) -> Parts {
        Parts {
            store,
            clock,
            connect,
            files: Arc::new(NoFiles),
            tools: Arc::new(WithoutTools),
            sound: Arc::new(WithoutSound),
            voices: Arc::new(WithoutVoices),
        }
    }
}

/// The same models every time.
#[async_trait]
impl Connect for Providers {
    async fn connect(&self, _: &NewSession) -> Providers {
        self.clone()
    }

    async fn provider(&self, _: Uuid) -> Option<Arc<dyn ChatProvider>> {
        None
    }
}

/// How many live updates a slow screen may fall behind before it misses some.
pub const LIVE_UPDATES: usize = 1024;
const COMMANDS: usize = 16;

/// Checks and saves a new draft. The first event of a conversation is always made here.
pub async fn create(store: &dyn EventStore, new: &NewSession) -> Result<(), Refused> {
    if new.kind != SessionKind::Conversation {
        return Err(Refused::NotInAftertalk);
    }
    store.create(&checked(new)?).await?;
    Ok(())
}

/// Makes an after-talk with one agent of a conversation that is over (AFT-01). Nothing else makes one, so it always
/// has one agent, no limits and no shots. `ids` are for the after-talk and for its copy of the agent.
pub async fn create_aftertalk(
    store: &dyn EventStore,
    parent: Parent,
    ids: (SessionId, AgentId),
    at: DateTime<Utc>,
) -> Result<(), Refused> {
    let before = read_before(store, parent).await?;
    before.session.check_aftertalk(parent.agent)?;
    let ended_with = before.setup.settings.after(&before.events);
    let mut agents = before.setup.agents.into_iter();
    let agent = agents.find(|agent| agent.id == parent.agent);
    let agent = NewAgent {
        id: ids.1,
        // Also a moderator speaks for itself there.
        role: Role::Speaker,
        // Its tools are off until the user turns them on (AFT-05).
        grants: Grants::new(),
        ..agent.ok_or(Refused::UnknownAgent)?
    };
    let new = NewSession {
        id: ids.0,
        kind: SessionKind::Aftertalk,
        parent: Some(parent),
        settings: Settings {
            user_takes_part: true,
            thinking_off_all: ended_with.thinking_off_all,
            ..Settings::default()
        },
        agents: vec![agent],
        at,
        ..before.setup
    };
    store.create(&new).await?;
    Ok(())
}

/// The setup as it would be saved, or why it is not possible.
pub fn checked(new: &NewSession) -> Result<NewSession, Refused> {
    let new = cleaned(new);
    let roles: Vec<Role> = new.agents.iter().map(|agent| agent.role).collect();
    check_setup(&roles, &new.settings).map_err(Refused::Setup)?;
    check_details(&new).map_err(Refused::Setup)?;
    Ok(new)
}

/// Names on one line, and no null characters, which Postgres cannot store. The rest of the text stays
/// as the user wrote it (AGT-05).
fn cleaned(new: &NewSession) -> NewSession {
    let mut new = new.clone();
    let user_name = new.user_name.as_deref().map(one_line);
    new.user_name = user_name.filter(|name| !name.is_empty());
    new.topic = one_line(&new.topic);
    new.terms = new.terms.replace('\0', "");
    let mut seen = HashSet::new();
    new.documents.retain(|document| seen.insert(*document));
    for agent in &mut new.agents {
        agent.name = one_line(&agent.name);
        agent.model = model_name(&agent.model);
        agent.system_prompt = agent.system_prompt.replace('\0', "");
        agent.reads_at_most = agent.reads_at_most.map(reading_limit);
    }
    new
}

/// The most files for one conversation (CONV-03).
const MAX_DOCUMENTS: usize = 20;

fn check_details(new: &NewSession) -> Result<(), SetupRefused> {
    if matches!(new.settings.time_limit, Some(TimeLimit::Until(end)) if end <= new.at) {
        return Err(SetupRefused::TimeHasPassed);
    }
    if new.topic.is_empty() {
        return Err(SetupRefused::NoTopic);
    }
    if new.documents.len() > MAX_DOCUMENTS {
        return Err(SetupRefused::TooManyDocuments);
    }
    let mut names: HashSet<String> = new.user_name.iter().map(|n| n.to_lowercase()).collect();
    let mut avatars = HashSet::new();
    for agent in &new.agents {
        check_agent_name(&agent.name)?;
        if agent.provider.is_some() && agent.model.is_empty() {
            return Err(SetupRefused::NoModel);
        }
        // `insert` says `false` when the set already has it.
        if !names.insert(agent.name.to_lowercase()) {
            return Err(SetupRefused::SameName);
        }
        if !avatars.insert(agent.avatar) {
            return Err(SetupRefused::SameAvatar);
        }
    }
    Ok(())
}

/// Call this once when the app starts, before opening anything. A conversation that was running when
/// the app crashed is paused, and one that was ending is ended (PRD section 5.1).
pub async fn recover(
    store: Arc<dyn EventStore>,
    clock: Arc<dyn Clock>,
) -> Result<Vec<SessionId>, StoreError> {
    let found = store.with_status(&UNFINISHED).await?;
    for id in &found {
        let (nobody, _) = broadcast::channel(1);
        recover_one(store.clone(), clock.clone(), nobody, *id).await?;
    }
    Ok(found)
}

/// The same for one conversation that halted. Anybody watching `live` sees what is saved. Never call
/// this while the conversation is open.
pub async fn recover_one(
    store: Arc<dyn EventStore>,
    clock: Arc<dyn Clock>,
    live: broadcast::Sender<Live>,
    id: SessionId,
) -> Result<(), StoreError> {
    let mut log = Log::read(store, clock, live, id).await?;
    for payload in interruption(&log.session, &log.progress) {
        log.record(payload).await?;
    }
    Ok(())
}

/// Controls one conversation. Copies control the same one.
///
/// When every copy is gone, the conversation is paused as if the app had closed, because nobody could
/// stop it any more.
#[derive(Clone)]
pub struct Conversation {
    id: SessionId,
    kind: SessionKind,
    store: Arc<dyn EventStore>,
    commands: mpsc::Sender<Command>,
    live: broadcast::Sender<Live>,
    /// Only the actor changes it.
    shot_waits: Arc<AtomicBool>,
}

impl Conversation {
    /// Opens a draft or a paused conversation without files, tools and sound. Nothing happens until `start` or `resume`.
    pub async fn open(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        connect: Arc<dyn Connect>,
        id: SessionId,
    ) -> Result<Conversation, Refused> {
        let (live, _) = broadcast::channel(LIVE_UPDATES);
        Conversation::open_on(live, Parts::new(store, clock, connect), id).await
    }

    /// Sends what happens to `live`, so that somebody can watch before the conversation is opened, and
    /// go on watching when it is opened again.
    pub async fn open_on(
        live: broadcast::Sender<Live>,
        parts: Parts,
        id: SessionId,
    ) -> Result<Conversation, Refused> {
        let store = parts.store.clone();
        let log = Log::read(store.clone(), parts.clock.clone(), live.clone(), id).await?;
        match log.session.status {
            SessionStatus::Draft | SessionStatus::Paused => {}
            SessionStatus::Running | SessionStatus::Ending => return Err(Refused::AlreadyOpen),
            SessionStatus::Ended => return Err(Refused::Over),
        }
        let kind = log.session.kind;
        let (commands, inbox) = mpsc::channel(COMMANDS);
        let actor = Actor::new(log, parts, inbox);
        let shot_waits = actor.shot_waits.clone();
        tokio::spawn(actor.run());
        Ok(Conversation {
            id,
            kind,
            store,
            commands,
            live,
            shot_waits,
        })
    }

    pub async fn start(&self) -> Result<(), Refused> {
        self.ask(Request::Control(Control::Start)).await
    }

    /// The current turn is finished first (RUN-05).
    pub async fn pause(&self) -> Result<(), Refused> {
        self.ask(Request::Control(Control::Pause)).await
    }

    pub async fn resume(&self) -> Result<(), Refused> {
        self.ask(Request::Control(Control::Resume)).await
    }

    /// Ends the conversation for good, and returns when it has ended (RUN-06). Stopping one that has
    /// already ended is not an error.
    ///
    /// An after-talk never ends, so there this only cuts off the answer, and returns at once.
    pub async fn stop(&self) -> Result<(), Refused> {
        match self.ask(Request::Control(Control::End)).await {
            Ok(()) | Err(Refused::Over) => {}
            Err(refused) => return Err(refused),
        }
        if self.kind == SessionKind::Aftertalk {
            return Ok(());
        }
        self.closed().await;
        match self.store.session(self.id).await?.status {
            SessionStatus::Ended => Ok(()),
            _ => Err(Refused::Halted),
        }
    }

    /// The message joins the conversation after the current turn. If it is `to` an agent, that agent
    /// speaks next (RUN-04).
    pub async fn say(&self, text: &str, to: Option<AgentId>) -> Result<(), Refused> {
        let text = text.to_owned();
        self.ask(Request::Say { text, to }).await
    }

    /// This agent speaks next, whatever the floor policy (RUN-02). Several picks wait in line.
    pub async fn pick(&self, agent: AgentId) -> Result<(), Refused> {
        self.ask(Request::Pick(agent)).await
    }

    /// The user fires at an agent (ELM-14). If that agent has the turn, it is cut off. If another one has it, the shot
    /// waits for the end of the turn, and can be taken back until then.
    pub async fn fire(&self, target: AgentId, reason: &str) -> Result<(), Refused> {
        let reason = reason.to_owned();
        self.ask(Request::Fire { target, reason }).await
    }

    /// If there is no shot that waits, nothing changes.
    pub async fn take_back_shot(&self) -> Result<(), Refused> {
        self.ask(Request::TakeBackShot).await
    }

    /// The rest of this turn is not spoken any more, and appears at once (VOI-06). If the turn is over already, nothing
    /// changes.
    pub async fn skip(&self, turn: Seq) -> Result<(), Refused> {
        self.ask(Request::Skip { turn }).await
    }

    pub async fn change(&self, setting: Setting) -> Result<(), Refused> {
        self.ask(Request::Change(setting)).await
    }

    /// Answers the question whether an agent may use a tool. `call` is the event in which it asked for it
    /// (TOOL-02).
    pub async fn approve(&self, call: Seq, yes: bool) -> Result<(), Refused> {
        self.ask(Request::Approve { call, yes }).await
    }

    /// What this agent may do with a tool from now on (TOOL-02).
    pub async fn grant(&self, agent: AgentId, tool: &str, mode: GrantMode) -> Result<(), Refused> {
        let tool = tool.to_owned();
        self.ask(Request::Grant { agent, tool, mode }).await
    }

    /// AFT-07: another model answers for the agent of an after-talk, from its next answer on. If that model cannot be
    /// reached, nothing changes.
    pub async fn change_model(&self, provider: Uuid, model: &str) -> Result<(), Refused> {
        let model = model.to_owned();
        self.ask(Request::ChangeModel { provider, model }).await
    }

    /// AFT-06: the agent of an after-talk was shot, and may now read the reason and what happened after that. It
    /// answers only when the user writes something.
    pub async fn tell_the_rest(&self) -> Result<(), Refused> {
        self.ask(Request::TellTheRest).await
    }

    /// Everything that happens from now on. For what came before, read the events from the store.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<Live> {
        self.live.subscribe()
    }

    /// Leaves the conversation so that it can be continued later, and waits until that is saved. Other
    /// copies of this `Conversation` stop working too.
    pub async fn close(&self) {
        // An error means that it has closed already.
        let _ = self.ask(Request::Leave).await;
        self.closed().await;
    }

    /// Has the user fired, and the shot is not saved yet, because somebody still speaks (ELM-14)?
    #[must_use]
    pub fn shot_waits(&self) -> bool {
        self.is_open() && self.shot_waits.load(Ordering::Acquire)
    }

    /// False once it has ended, halted or been closed.
    #[must_use]
    pub fn is_open(&self) -> bool {
        !self.commands.is_closed()
    }

    /// Waits until the conversation has ended, or has halted because it could not be saved.
    pub async fn closed(&self) {
        self.commands.closed().await;
    }

    async fn ask(&self, request: Request) -> Result<(), Refused> {
        let (answer, answered) = oneshot::channel();
        let command = Command { request, answer };
        if self.commands.send(command).await.is_ok()
            && let Ok(result) = answered.await
        {
            return result;
        }
        // The actor is gone.
        match self.store.session(self.id).await?.status {
            SessionStatus::Ended => Err(Refused::Over),
            _ => Err(Refused::Halted),
        }
    }
}
