//! What has to be done before a turn, so that everything fits into the prompt: finding out how much the model
//! reads, looking into the files, and summing up what was said long ago (CTX-01, CTX-03, CTX-04).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use hobha_context::{
    Budget, Files, Place, SummaryTask, fits_whole, has_room, next_summary, search_question,
};
use hobha_domain::{AgentId, CancelReason, EventPayload, WhyNoTools};
use hobha_llm::{
    ChatProvider, ChatRequest, ProviderError, StopReason, StreamItem, Thinking, ToolSpec, Usage,
    Window,
};
use hobha_tools::{Mode, Toolbox};
use tokio::time::{sleep, timeout};

use crate::actor::{Actor, Halt};
use crate::shots::FIRE_AT;
use crate::{Connect, Live, Refused};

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
    writer_budget: Option<Budget>,
    pub tools: Arc<dyn crate::Tools>,
    /// The tools that each agent could use. Filled before its first turn.
    pub toolboxes: HashMap<AgentId, Toolbox>,
    /// Agents whose models have said so.
    pub cannot_use_tools: HashSet<AgentId>,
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
        }
    }

    /// The user may have changed something since then.
    pub fn forget_sizes(&mut self) {
        self.budgets.clear();
        self.writer_budget = None;
        self.toolboxes.clear();
        self.cannot_use_tools.clear();
    }

    /// Also one that this conversation has no use for now.
    pub fn knows_tool(&self, name: &str) -> bool {
        self.tools.known().iter().any(|tool| tool.name == name)
    }

    pub fn budget(&self, agent: AgentId) -> Budget {
        let usual = || Budget::new(None, Window::UNKNOWN);
        self.budgets.get(&agent).copied().unwrap_or_else(usual)
    }

    pub fn read_less(&mut self, agent: AgentId) {
        let less = self.budget(agent).half();
        self.budgets.insert(agent, less);
    }
}

/// How the attempt to write a summary ended.
struct Written {
    answer: Result<String, ProviderError>,
    /// Also failed attempts can cost something.
    usage: Vec<Usage>,
}

impl Actor {
    /// The user's choice, or the cheapest model that is in the conversation anyway.
    pub async fn choose_writer(&mut self, connect: &dyn Connect) -> Result<(), Refused> {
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
        if !self.room.budgets.contains_key(&agent) {
            let provider = self.providers[&agent].clone();
            let model = self.model(agent);
            let Some(window) = self.wait_for(provider.window(&model)).await? else {
                return Ok(());
            };
            let chosen = self.setup_of(agent).and_then(|agent| agent.reads_at_most);
            self.room.budgets.insert(agent, Budget::new(chosen, window));
        }
        let budget = self.room.budget(agent);
        let documents = self.log.setup.documents.clone();
        if !self.room.toolboxes.contains_key(&agent) {
            let source = self.room.tools.clone();
            let setup = self.log.setup.clone();
            let Some(toolbox) = self.wait_for(source.toolbox(&setup, agent)).await? else {
                return Ok(());
            };
            self.room.toolboxes.insert(agent, toolbox);
        }
        let mut tools = self.tools_of(agent);
        if !has_room(&self.log.setup, agent, budget, &tools) {
            if !has_room(&self.log.setup, agent, budget, &[]) {
                return self.cannot_read_this(agent).await;
            }
            // It can still take part without them.
            tools.clear();
            self.say_tools_are_left_out(agent, WhyNoTools::NoRoom)
                .await?;
        }
        let files = self.room.files.clone();
        let most = budget.for_files();
        if !documents.is_empty() && self.room.whole.is_none() && self.room.tried < most {
            let Some(whole) = self.wait_for(files.whole(&documents, most)).await? else {
                return Ok(());
            };
            self.room.whole = whole;
            self.room.tried = most;
        }
        if let Some(task) = self.summary_for(agent, &tools) {
            return self.write_summary(agent, task).await;
        }
        let mut found = Vec::new();
        if let Files::Found(_) = self.files_for(budget) {
            let before = self.log.session.last_seq;
            let question = search_question(&self.log.setup, &self.log.events);
            match self.wait_for(files.find(&documents, &question)).await? {
                // If the user wrote something meanwhile, the agent should look for that too.
                Some(places) if self.log.session.last_seq == before => found = places,
                _ => return Ok(()),
            }
        }
        // Asked again, because the user may have changed a grant during the search.
        let policy = &self.log.policy;
        tools.retain(|tool| tool.name == FIRE_AT || policy.mode(&agent, &tool.name) != Mode::Deny);
        self.take_turn(agent, &found, tools).await
    }

    /// Whether an agent with this budget reads the files whole. The places are found later.
    pub fn files_for(&self, budget: Budget) -> Files<'_> {
        if self.log.setup.documents.is_empty() {
            return Files::None;
        }
        match &self.room.whole {
            Some(whole) if fits_whole(whole, budget) => Files::Whole(whole),
            _ => Files::Found(&[]),
        }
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

    fn summary_for(&self, agent: AgentId, tools: &[ToolSpec]) -> Option<SummaryTask> {
        let budget = self.room.budget(agent);
        let everyone = self.room.budgets.values().copied();
        let smallest = everyone.min_by_key(|budget| budget.prompt());
        let writer = self.room.writer_budget;
        next_summary(
            &self.log.setup,
            &self.log.session,
            &self.log.events,
            agent,
            (
                budget,
                smallest.unwrap_or(budget),
                writer.unwrap_or(Budget::new(None, Window::ON_THIS_COMPUTER)),
            ),
            self.files_for(budget),
            tools,
        )
    }

    async fn write_summary(&mut self, agent: AgentId, task: SummaryTask) -> Result<(), Halt> {
        self.log.send(Live::WritingSummary);
        let Some((provider, model)) = self.room.writer.clone() else {
            return Ok(()); // starting made sure that there is one
        };
        let Some(budget) = self.room.writer_budget else {
            // Now it is known how much can be summed up at once, so the task is made again.
            if let Some(window) = self.wait_for(provider.window(&model)).await? {
                self.room.writer_budget = Some(Budget::new(None, window));
            }
            return Ok(());
        };
        let request = ChatRequest {
            model: model.clone(),
            messages: task.messages.clone(),
            thinking: Thinking::Off, // or as little as the model can
            max_output_tokens: None,
            tools: Vec::new(),
            may_call: false,
        };
        let Some(written) = self.wait_for(write(&*provider, request)).await? else {
            return Ok(());
        };
        for usage in written.usage {
            self.record_usage(None, model.clone(), usage).await?;
        }
        let answer = match written.answer {
            Err(ProviderError::TooLong(_)) if budget.can_be_halved() => {
                self.room.writer_budget = Some(budget.half());
                return Ok(());
            }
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
        Ok(())
    }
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
