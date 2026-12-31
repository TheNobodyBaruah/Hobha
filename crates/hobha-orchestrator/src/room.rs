//! What has to be done before a turn, so that everything fits into the prompt: finding out how much the model
//! reads, looking into the files, and summing up what was said long ago (CTX-01, CTX-03, CTX-04).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt};
use hobha_context::{
    Budget, Files, Place, SummaryTask, fits_whole, has_room, next_summary, search_question,
};
use hobha_domain::{AgentId, CancelReason, EventPayload, WhyNoTools};
use hobha_llm::{
    ChatProvider, ChatRequest, ProviderError, StopReason, StreamItem, Thinking, ToolSpec, Usage,
    Window,
};
use hobha_store::StoreError;
use hobha_tools::{Mode, Toolbox};
use tokio::time::{sleep, timeout};

use crate::actor::{Actor, Halt};
use crate::known::Known;
use crate::shots::FIRE_AT;
use crate::{Connect, Live, Providers};

/// A model on this computer may need a minute for a summary. After this the conversation goes on without one.
const LONGEST_SUMMARY: Duration = Duration::from_secs(180);
/// The wait before the only second attempt.
const WAIT: Duration = Duration::from_secs(2);
/// To compare what models cost: about what a summary needs.
const USUAL_SUMMARY: Usage = Usage {
    input_tokens: 10_000,
    cached_input_tokens: 0,
    stored_input_tokens: 0,
    output_tokens: 1_000,
    cost_micros: None,
};

pub struct Room {
    files: Arc<dyn crate::Files>,
    /// Everything in the files, if that is little enough for at least one agent.
    whole: Option<Vec<Place>>,
    /// For how many tokens somebody has already tried to get it.
    tried: u64,
    /// Filled when an agent speaks for the first time, because a model on this computer has to be loaded.
    budgets: HashMap<AgentId, Budget>,
    /// The model that writes summaries.
    pub writer: Option<(Arc<dyn ChatProvider>, String)>,
    pub writer_budget: Option<Budget>,
    pub tools: Arc<dyn crate::Tools>,
    /// The tools that each agent could use. Filled before its first turn.
    pub toolboxes: HashMap<AgentId, Toolbox>,
    /// Agents whose models have said so.
    pub cannot_use_tools: HashSet<AgentId>,
    /// What was looked for last in the files, and the places that fit to it.
    searched: Option<(String, Vec<Place>)>,
}

/// Something that has to be known before a turn.
pub enum Learned {
    Budget(AgentId, Budget),
    Toolbox(AgentId, Toolbox),
    Whole {
        most: u64,
        files: Option<Vec<Place>>,
    },
    Places {
        question: String,
        places: Vec<Place>,
    },
}

impl Room {
    pub fn new(files: Arc<dyn crate::Files>, tools: Arc<dyn crate::Tools>) -> Room {
        Room {
            files,
            whole: None,
            tried: 0,
            budgets: HashMap::new(),
            writer: None,
            writer_budget: None,
            tools,
            toolboxes: HashMap::new(),
            cannot_use_tools: HashSet::new(),
            searched: None,
        }
    }

    /// The user may have changed something since then.
    pub fn forget_sizes(&mut self) {
        self.budgets.clear();
        self.writer_budget = None;
        self.toolboxes.clear();
        self.cannot_use_tools.clear();
        self.searched = None;
    }

    /// What has to be found out next, before anything can be said about the turn of this agent. The work does not begin
    /// before somebody waits for it.
    pub fn missing(
        &self,
        known: &Known,
        providers: &Providers,
        agent: AgentId,
    ) -> Option<BoxFuture<'static, Learned>> {
        if !self.budgets.contains_key(&agent) {
            let (provider, model) = (providers[&agent].clone(), known.model(agent));
            let chosen = known.setup_of(agent).and_then(|agent| agent.reads_at_most);
            let work = async move {
                let window = provider.window(&model).await;
                Learned::Budget(agent, Budget::new(chosen, window))
            };
            return Some(work.boxed());
        }
        if !self.toolboxes.contains_key(&agent) {
            let (tools, setup) = (self.tools.clone(), known.setup.clone());
            let work = async move { Learned::Toolbox(agent, tools.toolbox(&setup, agent).await) };
            return Some(work.boxed());
        }
        let most = self.budget(agent).for_files();
        if !known.setup.documents.is_empty() && self.whole.is_none() && self.tried < most {
            let (files, documents) = (self.files.clone(), known.setup.documents.clone());
            let work = async move {
                let files = files.whole(&documents, most).await;
                Learned::Whole { most, files }
            };
            return Some(work.boxed());
        }
        None
    }

    /// The search in the files, if this agent needs one that was not made yet.
    pub fn search(&self, known: &Known, agent: AgentId) -> Option<BoxFuture<'static, Learned>> {
        let question = self.question(known, agent)?;
        if self.places(&question).is_some() {
            return None;
        }
        let (files, documents) = (self.files.clone(), known.setup.documents.clone());
        let work = async move {
            let places = files.find(&documents, &question).await;
            Learned::Places { question, places }
        };
        Some(work.boxed())
    }

    pub fn learn(&mut self, learned: Learned) {
        match learned {
            Learned::Budget(agent, budget) => {
                self.budgets.insert(agent, budget);
            }
            Learned::Toolbox(agent, toolbox) => {
                self.toolboxes.insert(agent, toolbox);
            }
            Learned::Whole { most, files } => {
                self.whole = files;
                self.tried = most;
            }
            Learned::Places { question, places } => self.searched = Some((question, places)),
        }
    }

    /// What this agent would look for in the files. `None` if it reads them whole, or if there are none.
    fn question(&self, known: &Known, agent: AgentId) -> Option<String> {
        let files = self.files_for(known, self.budget(agent));
        matches!(files, Files::Found(_)).then(|| search_question(&known.story(), agent))
    }

    fn places(&self, question: &str) -> Option<&Vec<Place>> {
        let (last, places) = self.searched.as_ref()?;
        (last == question).then_some(places)
    }

    /// The places in the files for the next turn of this agent, once the search is done.
    pub fn found(&self, known: &Known, agent: AgentId) -> Vec<Place> {
        let question = self.question(known, agent);
        let places = question.and_then(|question| self.places(&question));
        places.cloned().unwrap_or_default()
    }

    /// Whether an agent with this budget reads the files whole. The places are found later.
    pub fn files_for(&self, known: &Known, budget: Budget) -> Files<'_> {
        if known.setup.documents.is_empty() {
            return Files::None;
        }
        match &self.whole {
            Some(whole) if fits_whole(whole, budget) => Files::Whole(whole),
            _ => Files::Found(&[]),
        }
    }

    pub fn summary_for(
        &self,
        known: &Known,
        agent: AgentId,
        tools: &[ToolSpec],
    ) -> Option<SummaryTask> {
        let budget = self.budget(agent);
        let everyone = self.budgets.values().copied();
        let smallest = everyone.min_by_key(|budget| budget.prompt());
        let usual = Budget::new(None, Window::ON_THIS_COMPUTER);
        next_summary(
            &known.story(),
            agent,
            (
                budget,
                smallest.unwrap_or(budget),
                self.writer_budget.unwrap_or(usual),
            ),
            self.files_for(known, budget),
            tools,
        )
    }

    /// Also one that this conversation has no use for now.
    pub fn knows_tool(&self, name: &str) -> bool {
        self.tools.known().iter().any(|tool| tool.name == name)
    }

    pub fn budget(&self, agent: AgentId) -> Budget {
        let usual = || Budget::new(None, Window::UNKNOWN);
        self.budgets.get(&agent).copied().unwrap_or_else(usual)
    }

    /// Whether everything was found out that is needed before a turn of this agent.
    pub fn knows(&self, agent: AgentId) -> bool {
        self.budgets.contains_key(&agent) && self.toolboxes.contains_key(&agent)
    }

    /// The service counts more than Hobha does. `false` if the writer cannot read any less.
    pub fn writer_reads_less(&mut self) -> bool {
        let less = self.writer_budget.filter(|budget| budget.can_be_halved());
        if let Some(budget) = less {
            self.writer_budget = Some(budget.half());
        }
        less.is_some()
    }

    pub fn read_less(&mut self, agent: AgentId) {
        let less = self.budget(agent).half();
        self.budgets.insert(agent, less);
    }
}

/// How the attempt to write a summary ended.
pub(crate) struct Written {
    pub answer: Result<String, ProviderError>,
    /// Also failed attempts can cost something.
    pub usage: Vec<Usage>,
}

impl Actor {
    /// The user's choice, or the cheapest model that is in the conversation anyway.
    pub async fn choose_writer(&mut self, connect: &dyn Connect) -> Result<(), StoreError> {
        let agents = &self.log.setup.agents;
        let chosen = self.log.app_settings().await?.summary_model;
        self.room.writer = None;
        if let Some(chosen) = chosen {
            let mut same = agents
                .iter()
                .filter(|a| a.provider == Some(chosen.provider));
            let known = same.find_map(|agent| self.providers.get(&agent.id).cloned());
            let provider = match known {
                Some(provider) => Some(provider),
                None => connect.provider(chosen.provider).await,
            };
            self.room.writer = provider.map(|provider| (provider, chosen.model));
        }
        if self.room.writer.is_none() {
            let models = agents.iter().filter_map(|agent| {
                let provider = self.providers.get(&agent.id)?.clone();
                Some((provider, agent.model.clone()))
            });
            self.room.writer = models.min_by_key(|(provider, model)| {
                let cost = provider.cost_of(model, &USUAL_SUMMARY);
                cost.unwrap_or(u64::MAX) // of several, the first
            });
        }
        Ok(())
    }

    /// Does one step towards the turn of this agent, or takes the turn if everything is ready. After a step
    /// the actor looks again at the time, the cost and who is next.
    pub async fn get_ready(&mut self, agent: AgentId) -> Result<(), Halt> {
        while let Some(work) = self.room.missing(&self.log, &self.providers, agent) {
            let Some(learned) = self.wait_for(work).await? else {
                return Ok(());
            };
            self.room.learn(learned);
        }
        let budget = self.room.budget(agent);
        let mut tools = self.room.tools_of(&self.log, agent);
        if !has_room(&self.log.story(), agent, budget, &tools) {
            if !has_room(&self.log.story(), agent, budget, &[]) {
                return self.cannot_read_this(agent).await;
            }
            // It can still take part without them.
            tools.clear();
            self.say_tools_are_left_out(agent, WhyNoTools::NoRoom)
                .await?;
        }
        if let Some(task) = self.room.summary_for(&self.log, agent, &tools) {
            // One that others will read as well may be on its way already, and there are never two at once.
            if self.early.is_some() {
                return self.wait_for_early_summary().await;
            }
            return self.write_summary(agent, task).await;
        }
        if let Some(work) = self.room.search(&self.log, agent) {
            let before = self.log.session.last_seq;
            match self.wait_for(work).await? {
                // If the user wrote something meanwhile, the agent should look for that too.
                Some(learned) if self.log.session.last_seq == before => self.room.learn(learned),
                _ => return Ok(()),
            }
        }
        let found = self.room.found(&self.log, agent);
        // Asked again, because the user may have changed a grant during the search.
        let policy = &self.log.policy;
        tools.retain(|tool| tool.name == FIRE_AT || policy.mode(&agent, &tool.name) != Mode::Deny);
        self.take_turn(agent, found, tools).await
    }

    /// A turn that fails at once, so that the user sees why, and the conversation pauses if it goes on.
    async fn cannot_read_this(&mut self, agent: AgentId) -> Result<(), Halt> {
        let turn = self
            .log
            .record(EventPayload::TurnStarted {
                agent,
                tools: Vec::new(),
            })
            .await?;
        let why = "the instructions of this agent and the terms are too long for what it may read. Make them \
                   shorter, let it read more, or give it another model";
        self.log
            .record(EventPayload::TurnCancelled {
                agent,
                turn,
                reason: Some(CancelReason::Failed(why.into())),
            })
            .await?;
        Ok(())
    }

    async fn write_summary(&mut self, agent: AgentId, task: SummaryTask) -> Result<(), Halt> {
        self.log.send(Live::WritingSummary);
        let Some((provider, model)) = self.room.writer.clone() else {
            return Ok(()); // starting made sure that there is one
        };
        if self.room.writer_budget.is_none() {
            // Now it is known how much can be summed up at once, so the task is made again.
            if let Some(window) = self.wait_for(provider.window(&model)).await? {
                self.room.writer_budget = Some(Budget::new(None, window));
            }
            return Ok(());
        }
        let request = summary_request(&model, &task);
        let Some(written) = self.wait_for(write(&*provider, request)).await? else {
            return Ok(());
        };
        for usage in written.usage {
            self.record_usage(None, model.clone(), usage).await?;
        }
        let answer = match written.answer {
            Err(ProviderError::TooLong(_)) if self.room.writer_reads_less() => return Ok(()),
            Err(error) => Err(error.to_string()),
            Ok(answer) => task
                .read(&answer)
                .ok_or_else(|| "the model wrote nothing new".to_owned()),
        };
        let payload = match answer {
            Ok(text) => EventPayload::SummaryCreated {
                up_to: task.up_to,
                text,
            },
            Err(why) => EventPayload::MessagesLeftOut {
                agent,
                up_to: task.must_go,
                why,
            },
        };
        self.log.record(payload).await?;
        self.early_has_failed = false;
        Ok(())
    }
}

pub(crate) fn summary_request(model: &str, task: &SummaryTask) -> ChatRequest {
    ChatRequest {
        model: model.to_owned(),
        messages: task.messages.clone(),
        thinking: Thinking::Off, // or as little as the model can
        max_output_tokens: None,
        tools: Vec::new(),
        may_call: false,
    }
}

/// Without a second attempt.
pub(crate) async fn write_once(provider: &dyn ChatProvider, request: ChatRequest) -> Written {
    let mut usage = Vec::new();
    let answer = timeout(LONGEST_SUMMARY, read(provider, request, &mut usage)).await;
    let answer = answer.unwrap_or(Err(ProviderError::Silent(LONGEST_SUMMARY)));
    Written { answer, usage }
}

async fn write(provider: &dyn ChatProvider, request: ChatRequest) -> Written {
    let mut usage = Vec::new();
    let work = async {
        let first = read(provider, request.clone(), &mut usage).await;
        match first {
            Err(error) if error.worth_retrying() => {
                sleep(WAIT).await;
                read(provider, request, &mut usage).await
            }
            other => other,
        }
    };
    let answer = timeout(LONGEST_SUMMARY, work).await;
    let answer = answer.unwrap_or(Err(ProviderError::Silent(LONGEST_SUMMARY)));
    Written { answer, usage }
}

/// The whole answer of a model.
async fn read(
    provider: &dyn ChatProvider,
    request: ChatRequest,
    used: &mut Vec<Usage>,
) -> Result<String, ProviderError> {
    let mut items = provider.stream(request);
    let mut answer = String::new();
    while let Some(item) = items.next().await {
        match item? {
            StreamItem::TextDelta(text) => answer.push_str(&text),
            StreamItem::Usage(usage) => used.push(usage),
            StreamItem::Done(StopReason::Filtered) => {
                return Err(ProviderError::Broken("the provider held it back".into()));
            }
            StreamItem::Done(_) => return Ok(answer),
            StreamItem::ThoughtDelta(_)
            | StreamItem::SummaryDelta(_)
            | StreamItem::ReasoningData(_)
            | StreamItem::CallBegins
            | StreamItem::ToolCall(_) => {} // it was told about none
        }
    }
    Err(ProviderError::Broken("it ended too early".into()))
}
