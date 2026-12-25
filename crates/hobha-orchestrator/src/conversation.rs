use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use hobha_domain::{
    AgentId, Control, Role, SessionId, SessionStatus, Setting, SetupRefused, check_setup,
    interruption, one_line,
};
use hobha_llm::ChatProvider;
use hobha_store::{EventStore, NewSession, StoreError};
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::actor::{Actor, Command, Request};
use crate::log::Log;
use crate::{Clock, Live, Refused};

/// How to reach each agent's model.
pub type Providers = HashMap<AgentId, Arc<dyn ChatProvider>>;

/// How many live updates a slow screen may fall behind before it misses some.
const LIVE_UPDATES: usize = 1024;
const COMMANDS: usize = 16;

/// Checks and saves a new draft. The first event of a conversation is always made here.
pub async fn create(store: &dyn EventStore, new: &NewSession) -> Result<(), Refused> {
    let new = cleaned(new);
    let roles: Vec<Role> = new.agents.iter().map(|agent| agent.role).collect();
    check_setup(&roles, &new.settings).map_err(Refused::Setup)?;
    check_names(&new).map_err(Refused::Setup)?;
    store.create(&new).await?;
    Ok(())
}

/// Names on one line, and no null characters, which Postgres cannot store. The rest of the text stays
/// as the user wrote it (AGT-05).
fn cleaned(new: &NewSession) -> NewSession {
    let mut new = new.clone();
    let user_name = new.user_name.as_deref().map(one_line);
    new.user_name = user_name.filter(|name| !name.is_empty());
    new.topic = one_line(&new.topic);
    new.terms = new.terms.replace('\0', "");
    for agent in &mut new.agents {
        agent.name = one_line(&agent.name);
        agent.avatar_id = one_line(&agent.avatar_id);
        agent.model = one_line(&agent.model);
        agent.system_prompt = agent.system_prompt.replace('\0', "");
    }
    new
}

fn check_names(new: &NewSession) -> Result<(), SetupRefused> {
    if new.topic.is_empty() {
        return Err(SetupRefused::NoTopic);
    }
    let mut names: HashSet<String> = new.user_name.iter().map(|n| n.to_lowercase()).collect();
    let mut avatars = HashSet::new();
    for agent in &new.agents {
        if agent.name.is_empty() {
            return Err(SetupRefused::NoName);
        }
        // `insert` says `false` when the set already has it.
        if !names.insert(agent.name.to_lowercase()) {
            return Err(SetupRefused::SameName);
        }
        if !avatars.insert(&agent.avatar_id) {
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
    let found = store.unfinished().await?;
    for id in &found {
        let (nobody, _) = broadcast::channel(1);
        let mut log = Log::read(store.clone(), clock.clone(), nobody, *id).await?;
        for payload in interruption(&log.session, &log.progress) {
            log.record(payload).await?;
        }
    }
    Ok(found)
}

/// Controls one conversation. Copies control the same one.
///
/// When every copy is gone, the conversation is paused as if the app had closed, because nobody could
/// stop it any more.
#[derive(Clone)]
pub struct Conversation {
    id: SessionId,
    store: Arc<dyn EventStore>,
    commands: mpsc::Sender<Command>,
    live: broadcast::Sender<Live>,
}

impl Conversation {
    /// Opens a draft or a paused conversation. Nothing happens until `start` or `resume`.
    pub async fn open(
        store: Arc<dyn EventStore>,
        clock: Arc<dyn Clock>,
        providers: Providers,
        id: SessionId,
    ) -> Result<Conversation, Refused> {
        let (live, _) = broadcast::channel(LIVE_UPDATES);
        let log = Log::read(store.clone(), clock, live.clone(), id).await?;
        match log.session.status {
            SessionStatus::Draft | SessionStatus::Paused => {}
            SessionStatus::Running | SessionStatus::Ending => return Err(Refused::AlreadyOpen),
            SessionStatus::Ended => return Err(Refused::Over),
        }
        for seat in &log.session.seats {
            if !providers.contains_key(&seat.id) {
                return Err(Refused::NoProvider(seat.id));
            }
        }
        let (commands, inbox) = mpsc::channel(COMMANDS);
        tokio::spawn(Actor::new(log, providers, inbox).run());
        Ok(Conversation {
            id,
            store,
            commands,
            live,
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
    pub async fn stop(&self) -> Result<(), Refused> {
        match self.ask(Request::Control(Control::End)).await {
            Ok(()) | Err(Refused::Over) => {}
            Err(refused) => return Err(refused),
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

    pub async fn change(&self, setting: Setting) -> Result<(), Refused> {
        self.ask(Request::Change(setting)).await
    }

    /// Everything that happens from now on. For what came before, read the events from the store.
    #[must_use]
    pub fn watch(&self) -> broadcast::Receiver<Live> {
        self.live.subscribe()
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
