//! One turn of an agent. Its model is asked, may use tools and is then asked again, until it has answered.

use futures::StreamExt;
use futures::stream::BoxStream;
use hobha_context::{Files, Offer, Place, build_prompt, may_ask, named_sources};
use hobha_domain::{
    AgentId, Author, CancelReason, EndReason, EventPayload, Seq, SessionStatus, Source, Thought,
    WhyNoTools,
};
use hobha_llm::{ChatRequest, StopReason, ToolCall, ToolSpec, Usage};
use hobha_store::StoreError;
use hobha_voice::Spent;
use serde_json::Value;
use tokio::time::{Instant, sleep, sleep_until};

use crate::Live;
use crate::actor::{Actor, Halt, Next};
use crate::aloud::{Aloud, Bill, Step};
use crate::attempts::{TurnItem, attempts};
use crate::known::Known;
use crate::room::Room;
use crate::shots::Shot;

/// How often a model may use tools in one turn (TOOL-09).
const MOST_CALLS: u32 = 8;

/// The turn that goes on now. Services check that nothing at the beginning of a request changes while a model
/// uses tools, so what is in here stays the same until it has answered.
pub(crate) struct Turn {
    pub agent: AgentId,
    pub began: Seq,
    /// The places in files that fit to what was said last, if they are not read whole.
    found: Vec<Place>,
    /// What the model is told about.
    pub tools: Vec<ToolSpec>,
    thinking: hobha_llm::Thinking,
    /// How often it has asked for tools, and how many calls that were together.
    pub step: u32,
    pub calls: u32,
    /// How many tokens all of that takes in the prompt.
    pub used: u64,
    was_too_long: bool,
    /// What the tools gave was too much for the model.
    without_results: bool,
}

impl Turn {
    pub fn new(
        known: &Known,
        agent: AgentId,
        began: Seq,
        found: Vec<Place>,
        tools: Vec<ToolSpec>,
    ) -> Turn {
        Turn {
            agent,
            began,
            found,
            tools,
            thinking: known.thinking(agent),
            step: 0,
            calls: 0,
            used: 0,
            was_too_long: false,
            without_results: false,
        }
    }
}

/// What a model has given so far to one request.
#[derive(Default)]
pub(crate) struct Reply {
    pub text: String,
    thought: String,
    /// The provider showed only a summary of the thinking (THK-01).
    is_summary: bool,
    /// The places in files that the model was given.
    given: Vec<Source>,
    /// What the model needs back with this reply (THK-04).
    pub data: Option<Value>,
    pub calls: Vec<ToolCall>,
    /// For each call, how long `text` was when the model began it.
    pub before_calls: Vec<usize>,
    /// Nothing is done about the `calls`, for this reason.
    pub too_late: Option<&'static str>,
    usage: Vec<Usage>,
    /// Speaks the text. `None` if it is only written.
    pub aloud: Option<Aloud>,
    /// This much of the text stays, whatever happens to the model, because some of it was heard.
    pub stays: usize,
    pub spoken_ms: u32,
}

/// What comes next while a model writes and its voice speaks.
enum Came {
    Item(Option<TurnItem>),
    Voice(Step),
}

pub(crate) enum ReplyEnd {
    Finished(StopReason),
    /// It waits for its tools.
    UsesTools,
    Failed(String),
    /// The model cannot read this much.
    TooLong(String),
    /// The model does not know how to use tools.
    NoTools(String),
    /// By Stop, because the time was up, or because the user fired at the agent.
    CutOff,
    /// The agent removes another one, and says nothing more (ELM-04).
    Fires(Shot),
}

/// What came of waiting for something during a turn.
pub(crate) enum Waited<T> {
    Done(T),
    /// By Stop, because the time was up, or because the user fired at the agent.
    CutOff,
    /// The user or the clock did something. The turn goes on, and so does the work.
    GoOn,
}

impl Actor {
    pub(crate) async fn take_turn(
        &mut self,
        agent: AgentId,
        found: Vec<Place>,
        tools: Vec<ToolSpec>,
    ) -> Result<(), Halt> {
        let began = self.log.record(turn_begins(agent, &tools)).await?;
        let mut turn = Turn::new(&self.log, agent, began, found, tools);
        self.grace_ends = None;
        self.speaks = self.will_speak(agent);
        let (reply, end) = loop {
            let (mut reply, end) = self.ask_model(&turn).await?;
            let end = self.say_the_rest(&turn, &mut reply, end).await?;
            match end {
                ReplyEnd::UsesTools => {
                    if let Some(end) = self.use_tools(&mut turn, &mut reply).await? {
                        break (reply, end);
                    }
                }
                // The service counts more than Hobha does. With half of it, it should fit (CTX-04).
                ReplyEnd::TooLong(_) if !turn.was_too_long => {
                    turn.was_too_long = true;
                    self.room.read_less(agent);
                }
                ReplyEnd::TooLong(_) if turn.step > 0 && !turn.without_results => {
                    turn.without_results = true;
                }
                ReplyEnd::NoTools(_) if !turn.tools.is_empty() => {
                    turn.tools.clear();
                    self.room.cannot_use_tools.insert(agent);
                    self.say_tools_are_left_out(agent, WhyNoTools::ModelCannot)
                        .await?;
                }
                ReplyEnd::TooLong(why) | ReplyEnd::NoTools(why) => {
                    break (reply, ReplyEnd::Failed(why));
                }
                end => break (reply, end),
            }
            let spent = std::mem::take(&mut reply.usage);
            self.log.record_together(self.usage(agent, spent)).await?;
        };
        // Taken back, because an after-talk goes on after it.
        let stopped = std::mem::take(&mut self.stop_now);
        if stopped && !self.is_aftertalk() && self.log.session.status == SessionStatus::Running {
            self.end(EndReason::UserStopped).await?;
        }
        self.save_reply(&turn, reply, end).await?;
        for payload in std::mem::take(&mut self.meanwhile) {
            // It could speak when the user picked it, but this turn may have removed it.
            if let EventPayload::SpeakerPicked { agent } = payload
                && self.check_can_speak(agent).is_err()
            {
                continue;
            }
            self.log.record(payload).await?;
        }
        self.meet_the_new_model().await?;
        if self.is_aftertalk() {
            self.sound.has_spoken(self.log.session.id);
        }
        Ok(())
    }

    /// Waits during a turn. The work is not lost if something else comes first, so it can be waited for again.
    pub(crate) async fn wait_in_turn<T>(
        &mut self,
        work: impl Future<Output = T>,
    ) -> Result<Waited<T>, Halt> {
        let time = self.next_look();
        let grace_ends = self.grace_ends;
        // With `biased`, the first one that is ready wins, so Stop is never kept waiting by a model that
        // talks fast.
        let next = tokio::select! {
            biased;
            command = self.inbox.recv() => Next::Command(command),
            () = sleep_until(grace_ends.unwrap_or_else(Instant::now)), if grace_ends.is_some() => {
                Next::GraceIsOver
            }
            done = work => Next::Done(done),
            () = sleep(time), if grace_ends.is_none() => Next::LookAtTheTime,
        };
        match next {
            Next::Command(None) => return Err(Halt::NobodyLeft),
            Next::Command(Some(command)) => {
                self.handle(command, true).await?;
                if self.user_cuts_off() {
                    return Ok(Waited::CutOff);
                }
            }
            Next::GraceIsOver => return Ok(Waited::CutOff),
            Next::Done(done) => return Ok(Waited::Done(done)),
            Next::LookAtTheTime => {
                if self.look_at_the_time().await? && !self.only_speaks {
                    self.grace_ends = Some(Instant::now() + self.last_speaker_time());
                }
            }
        }
        Ok(Waited::GoOn)
    }

    /// Asks the model once, and listens until it is done.
    async fn ask_model(&mut self, turn: &Turn) -> Result<(Reply, ReplyEnd), Halt> {
        let has_to_answer = self.room.has_to_answer(&self.log, turn);
        let (request, given) = self.room.request(&self.log, turn, has_to_answer.is_none());
        let (mut items, first) = match self.prepared_for(turn.agent, &request).await? {
            Some(prepared) => {
                let (items, first, bill) = prepared.now();
                self.adopted.push(bill);
                (items, first)
            }
            // Starting and resuming made sure that every agent has a provider.
            None => (attempts(self.providers[&turn.agent].clone(), request), None),
        };
        let mut reply = Reply {
            given,
            aloud: self.aloud(turn.agent),
            ..Reply::default()
        };
        if let Some(aloud) = &mut reply.aloud {
            aloud.first = first;
        }
        let end = loop {
            let next = next_of(&mut items, &mut reply.aloud);
            let item = match self.wait_in_turn(next).await? {
                Waited::Done(Came::Item(item)) => item,
                Waited::Done(Came::Voice(step)) => {
                    self.step(turn, &mut reply, step);
                    continue;
                }
                Waited::GoOn => {
                    self.heed_the_user(turn, &mut reply);
                    continue;
                }
                Waited::CutOff => break ReplyEnd::CutOff,
            };
            match item {
                Some(TurnItem::Finished(reason)) if reply.calls.is_empty() => {
                    break ReplyEnd::Finished(reason);
                }
                Some(TurnItem::Finished(StopReason::UsesTools)) if has_to_answer.is_none() => {
                    break ReplyEnd::UsesTools;
                }
                // It asked for a tool although it had to answer, or was cut off while it asked. The model gets
                // no answer to that, so it must not be shown it again either.
                Some(TurnItem::Finished(_)) => {
                    reply.data = None;
                    reply.too_late = has_to_answer;
                    break if reply.text.trim().is_empty() {
                        ReplyEnd::Failed("the model asked for a tool instead of answering".into())
                    } else {
                        ReplyEnd::Finished(StopReason::Finished)
                    };
                }
                Some(TurnItem::Failed(why)) => break ReplyEnd::Failed(why),
                Some(TurnItem::TooLong(why)) => break ReplyEnd::TooLong(why),
                Some(TurnItem::NoTools(why)) => break ReplyEnd::NoTools(why),
                // What was heard cannot be said once more in other words.
                Some(TurnItem::Retrying { why, .. }) if reply.was_heard() => {
                    break ReplyEnd::Failed(why);
                }
                Some(item) => self.hear(turn, &mut reply, item),
                None => break ReplyEnd::Failed("the model gave no answer".into()),
            }
        };
        // Here `items` is dropped, which cancels the request if it is still open.
        Ok((reply, end))
    }

    fn hear(&self, turn: &Turn, reply: &mut Reply, item: TurnItem) {
        let (agent, turn) = (turn.agent, turn.began);
        reply.is_summary |= matches!(item, TurnItem::Summary(_));
        match item {
            TurnItem::Text(text) => {
                reply.text.push_str(&text);
                match &mut reply.aloud {
                    None => self.log.send(Live::Text { agent, turn, text }),
                    // Later words may come after a shot, and then nobody hears them (ELM-05).
                    Some(aloud) if reply.before_calls.is_empty() => aloud.add(&text),
                    Some(_) => {}
                }
            }
            TurnItem::Thought(text) | TurnItem::Summary(text) => {
                reply.thought.push_str(&text);
                self.log.send(Live::Thought { agent, turn, text });
            }
            TurnItem::Data(data) => reply.data = Some(data),
            TurnItem::CallBegins => reply.before_calls.push(reply.text.len()),
            TurnItem::Call(call) => reply.calls.push(call),
            TurnItem::Usage(usage) => reply.usage.push(usage),
            TurnItem::Retrying {
                wait,
                rate_limit,
                why,
            } => {
                reply.text.clear();
                reply.thought.clear();
                reply.is_summary = false;
                reply.data = None;
                reply.calls.clear();
                reply.before_calls.clear();
                reply.aloud = self.aloud(agent);
                self.log.send(Live::Retrying {
                    agent,
                    turn,
                    seconds: wait.as_secs_f64().ceil() as u64,
                    rate_limit,
                    why,
                });
            }
            TurnItem::Finished(_)
            | TurnItem::Failed(_)
            | TurnItem::TooLong(_)
            | TurnItem::NoTools(_) => {}
        }
    }

    /// The message, or the reason why there is none, comes last, because it closes the turn. Only a shot comes
    /// after it, so that everybody who heard the agent until then also hears its last words. All of it is saved
    /// together, so there is never half a shot (ELM-04).
    async fn save_reply(
        &mut self,
        turn: &Turn,
        mut reply: Reply,
        end: ReplyEnd,
    ) -> Result<(), Halt> {
        let agent = turn.agent;
        // Data of half a reply would be refused.
        if !matches!(end, ReplyEnd::Finished(StopReason::Finished)) {
            reply.data = None;
        }
        let mut events = self.what_it_took(turn, &mut reply);
        if let Some(why) = reply.too_late {
            let calls = std::mem::take(&mut reply.calls);
            events.extend(self.calls_too_late(turn, calls, why, events.len()));
        }
        let nothing_said = reply.text.trim().is_empty();
        let sources = named_sources(&reply.text, &reply.given, &self.log.story(), agent);
        let cancelled = |reason| EventPayload::TurnCancelled {
            agent,
            turn: turn.began,
            reason: Some(reason),
        };
        let cut_off = !matches!(end, ReplyEnd::Finished(StopReason::Finished));
        let (mut shot, mut hit) = (None, None);
        events.push(match end {
            ReplyEnd::Failed(why) | ReplyEnd::TooLong(why) | ReplyEnd::NoTools(why) => {
                cancelled(CancelReason::Failed(why))
            }
            ReplyEnd::CutOff | ReplyEnd::UsesTools if nothing_said => {
                cancelled(CancelReason::Stopped)
            }
            ReplyEnd::Fires(allowed) => {
                hit = Some(allowed.target);
                shot = Some(EventPayload::ShotFired {
                    shooter: Author::Agent(agent),
                    target: allowed.target,
                    reason: allowed.reason,
                });
                if nothing_said {
                    cancelled(CancelReason::Fired)
                } else {
                    said(agent, reply.text, false, reply.spoken_ms, sources)
                }
            }
            ReplyEnd::CutOff | ReplyEnd::UsesTools | ReplyEnd::Finished(_) => {
                said(agent, reply.text, cut_off, reply.spoken_ms, sources)
            }
        });
        events.extend(shot);
        self.log.record_together(events).await?;
        if let Some(target) = hit {
            self.scene_begins(Author::Agent(agent), target);
        }
        Ok(())
    }

    /// The thinking and the costs of a reply.
    pub(crate) fn what_it_took(&mut self, turn: &Turn, reply: &mut Reply) -> Vec<EventPayload> {
        let thought = |thought| EventPayload::ThoughtRecorded {
            agent: turn.agent,
            turn: turn.began,
            thought,
        };
        let mut events = Vec::new();
        let thinking = std::mem::take(&mut reply.thought);
        if !thinking.is_empty() {
            events.push(thought(if reply.is_summary {
                Thought::Summary(thinking)
            } else {
                Thought::Raw(thinking)
            }));
        }
        events.extend(self.usage(turn.agent, std::mem::take(&mut reply.usage)));
        events.extend(self.voice_costs());
        let data = reply.data.take().map(Thought::ProviderData);
        events.extend(data.map(thought));
        events
    }

    pub(crate) fn usage(&self, agent: AgentId, usage: Vec<Usage>) -> Vec<EventPayload> {
        let model = self.log.model(agent);
        let usage = usage.into_iter();
        usage
            .map(|usage| usage_event(Some(agent), model.clone(), usage))
            .collect()
    }

    /// What the voices have cost since this was asked last, together for each agent (RUN-09).
    pub(crate) fn voice_costs(&mut self) -> Vec<EventPayload> {
        let mut all: Vec<(AgentId, Spent)> = Vec::new();
        let bills = self.adopted.iter().chain([&self.bill]);
        for (agent, spent) in bills.flat_map(Bill::take) {
            let same = all
                .iter_mut()
                .find(|(other, sum)| *other == agent && sum.model == spent.model);
            match same {
                Some((_, sum)) => add(&mut sum.usage, spent.usage),
                None => all.push((agent, spent)),
            }
        }
        // Looked at after they were emptied. What is written on a closed one before that is not lost.
        self.adopted
            .retain(|bill| !bill.is_closed() || !bill.is_empty());
        let events = all.into_iter();
        events
            .map(|(agent, spent)| usage_event(Some(agent), spent.model.into(), spent.usage))
            .collect()
    }

    /// `agent` is `None` for a summary, which is for everyone.
    pub(crate) async fn record_usage(
        &mut self,
        agent: Option<AgentId>,
        model: String,
        usage: Usage,
    ) -> Result<(), StoreError> {
        self.log.record(usage_event(agent, model, usage)).await?;
        Ok(())
    }
}

impl Room {
    pub fn request(
        &self,
        known: &Known,
        turn: &Turn,
        may_call: bool,
    ) -> (ChatRequest, Vec<Source>) {
        let agent = turn.agent;
        let budget = self.budget(agent);
        let files = match self.files_for(known, budget) {
            Files::Found(_) => Files::Found(&turn.found),
            other => other,
        };
        let offer = Offer {
            tools: &turn.tools,
            without_results: turn.without_results,
        };
        let prompt = build_prompt(&known.story(), agent, budget, files, offer);
        let request = ChatRequest {
            model: known.model(agent),
            messages: prompt.messages,
            thinking: turn.thinking,
            // Thinking would count towards it, so a short limit could leave no answer. The prompt
            // asks for short turns instead.
            max_output_tokens: None,
            tools: turn.tools.clone(),
            may_call,
        };
        (request, prompt.sources)
    }

    /// Why the agent may not use any more tools in this turn, if that is so. The text is for the agent.
    pub fn has_to_answer(&self, known: &Known, turn: &Turn) -> Option<&'static str> {
        let progress = &known.progress;
        let budget = self.budget(turn.agent);
        if turn.tools.is_empty() || turn.without_results || turn.calls >= MOST_CALLS {
            Some("No more tools in this turn. Answer now.")
        } else if known.session.status != SessionStatus::Running {
            Some("The time is up. Answer now.")
        } else if progress.cost_limit_reached() || progress.cost_limit_fails() {
            Some("The limit for costs is reached. Answer now.")
        } else if !may_ask(budget, turn.used) {
            Some("There is no room for anything more to read. Answer now.")
        } else {
            None
        }
    }
}

impl Reply {
    fn was_heard(&self) -> bool {
        self.stays > 0 || self.aloud.as_ref().is_some_and(Aloud::has_begun)
    }
}

/// It may be dropped at any moment and asked again.
async fn next_of(items: &mut BoxStream<'static, TurnItem>, aloud: &mut Option<Aloud>) -> Came {
    let Some(aloud) = aloud else {
        return Came::Item(items.next().await);
    };
    tokio::select! {
        biased;
        step = aloud.next() => Came::Voice(step),
        item = items.next() => Came::Item(item),
    }
}

pub(crate) fn turn_begins(agent: AgentId, tools: &[ToolSpec]) -> EventPayload {
    EventPayload::TurnStarted {
        agent,
        tools: tools.iter().map(|tool| tool.name.clone()).collect(),
    }
}

pub(crate) fn said(
    agent: AgentId,
    text: String,
    cut_off: bool,
    spoken_ms: u32,
    sources: Vec<Source>,
) -> EventPayload {
    EventPayload::MessageCommitted {
        author: Author::Agent(agent),
        text,
        to: None,
        replying_to: None,
        cut_off,
        spoken_ms,
        sources,
    }
}

fn add(sum: &mut Usage, more: Usage) {
    sum.input_tokens += more.input_tokens;
    sum.cached_input_tokens += more.cached_input_tokens;
    sum.stored_input_tokens += more.stored_input_tokens;
    sum.output_tokens += more.output_tokens;
    // If one of them is not known, the sum is not known either.
    sum.cost_micros = sum
        .cost_micros
        .zip(more.cost_micros)
        .map(|(one, other)| one + other);
}

pub(crate) fn usage_event(agent: Option<AgentId>, model: String, usage: Usage) -> EventPayload {
    EventPayload::UsageRecorded {
        agent,
        model,
        input_tokens: usage.input_tokens,
        cached_input_tokens: usage.cached_input_tokens,
        stored_input_tokens: usage.stored_input_tokens,
        output_tokens: usage.output_tokens,
        cost_micros: usage.cost_micros,
    }
}
