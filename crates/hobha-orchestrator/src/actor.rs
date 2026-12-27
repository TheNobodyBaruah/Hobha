//! The task that owns one running conversation.
//!
//! It waits for several things at once with `select!`: a request from the user, the next words from a
//! model, and the clock. `select!` drops whatever it was not waiting for in the end, so nothing is
//! saved inside it. Otherwise a save could be dropped halfway, and nobody would know whether it
//! happened.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use futures::StreamExt;
use hobha_context::{Files, Place, build_prompt, named_sources};
use hobha_domain::{
    AgentId, Author, CancelReason, Control, EndReason, EventPayload, FloorDecision, Outcome, Seq,
    SessionStatus, Setting, Settings, SetupRefused, Source, Thinking, Thought, TimeLimit, control,
    enough_speakers, interruption,
};
use hobha_llm::{ChatRequest, StopReason, Usage};
use hobha_store::{NewAgent, StoreError};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, sleep_until};

use crate::attempts::{TurnItem, attempts};
use crate::log::Log;
use crate::room::Room;
use crate::{Connect, Live, Providers, Refused};

/// RUN-08: when agents are told to wrap up.
const WARNING: TimeDelta = TimeDelta::seconds(60);
/// A paused conversation with a clock-time limit warns the user earlier, and never ends without it
/// (the owner's decision).
const WARNING_WHILE_PAUSED: TimeDelta = TimeDelta::seconds(120);
/// RUN-10.
const FAILURES_BEFORE_PAUSE: u32 = 3;
/// The computer may sleep, or its clock may be changed, so the time is looked at again this often.
const LONGEST_SLEEP: Duration = Duration::from_secs(10);

pub struct Command {
    pub request: Request,
    pub answer: oneshot::Sender<Result<(), Refused>>,
}

pub enum Request {
    Control(Control),
    Say {
        text: String,
        to: Option<AgentId>,
    },
    Pick(AgentId),
    Change(Setting),
    /// The app is closing.
    Leave,
}

pub struct Actor {
    pub(crate) log: Log,
    connect: Arc<dyn Connect>,
    /// How to reach every agent's model. Filled at each start and resume.
    pub(crate) providers: Providers,
    /// How much each model reads, and what there is to read.
    pub(crate) room: Room,
    inbox: mpsc::Receiver<Command>,
    /// When the last warning said the conversation would end. `None` if there was none since it was
    /// opened, or since the limit changed.
    announced_end: Option<DateTime<Utc>>,
    /// Pause was pressed during a turn.
    pause_after_turn: bool,
    /// Stop was pressed during a turn.
    stop_now: bool,
    /// What the user wrote during a turn, and whom they picked. Saved after it, because the end of a
    /// turn crosses its agent off the list of those who go next.
    meanwhile: Vec<EventPayload>,
}

/// Why the actor stops working before the conversation has ended.
pub(crate) enum Halt {
    /// Every `Conversation` is gone, or the app is closing.
    NobodyLeft,
    Store(StoreError),
}

impl From<StoreError> for Halt {
    fn from(error: StoreError) -> Halt {
        Halt::Store(error)
    }
}

/// What came first.
enum Next {
    Command(Option<Command>),
    Item(Option<TurnItem>),
    LookAtTheTime,
    GraceIsOver,
}

/// What a model has given so far in one turn.
#[derive(Default)]
struct Reply {
    text: String,
    thought: String,
    /// The provider showed only a summary of the thinking (THK-01).
    is_summary: bool,
    /// The places in files that the model was given.
    given: Vec<Source>,
    /// What the model needs back with this reply (THK-04).
    data: Option<Value>,
    usage: Vec<Usage>,
}

enum TurnEnd {
    Finished(StopReason),
    Failed(String),
    /// By Stop, or because the time was up.
    CutOff,
}

impl Actor {
    pub fn new(
        log: Log,
        connect: Arc<dyn Connect>,
        files: Arc<dyn crate::Files>,
        inbox: mpsc::Receiver<Command>,
    ) -> Actor {
        Actor {
            announced_end: None,
            log,
            connect,
            providers: Providers::new(),
            room: Room::new(files),
            inbox,
            pause_after_turn: false,
            stop_now: false,
            meanwhile: Vec::new(),
        }
    }

    pub async fn run(mut self) {
        let result = match self.work().await {
            Err(Halt::NobodyLeft) => self.leave().await,
            Err(Halt::Store(error)) => Err(error),
            Ok(()) => Ok(()),
        };
        // After a failed save the actor must not guess what was saved. It stops, and `recover` works
        // out the rest from the store.
        if let Err(error) = result {
            self.inbox.close(); // so that whoever hears about it can already open it again
            let why = error.to_string();
            self.log.send(Live::Halted { why });
        }
    }

    /// Leaves the conversation so that it can be continued later.
    async fn leave(&mut self) -> Result<(), StoreError> {
        for payload in std::mem::take(&mut self.meanwhile) {
            self.log.record(payload).await?;
        }
        for payload in interruption(&self.log.session, &self.log.progress) {
            self.log.record(payload).await?;
        }
        Ok(())
    }

    async fn work(&mut self) -> Result<(), Halt> {
        loop {
            match self.log.session.status {
                SessionStatus::Ended => return Ok(()),
                SessionStatus::Ending => {
                    self.log.record(EventPayload::SessionEnded {}).await?;
                }
                SessionStatus::Draft | SessionStatus::Paused => {
                    if !self.look_at_the_time().await? {
                        self.wait().await?;
                    }
                }
                SessionStatus::Running => self.go_on().await?,
            }
        }
    }

    /// The next step of a running conversation, when nobody is speaking.
    async fn go_on(&mut self) -> Result<(), Halt> {
        if self.look_at_the_time().await? {
            return Ok(());
        }
        let progress = &self.log.progress;
        let after_failures = progress.failed_in_a_row >= FAILURES_BEFORE_PAUSE;
        let cost_unknown = progress.cost_limit_fails();
        if self.pause_after_turn || after_failures || cost_unknown {
            self.pause_after_turn = false;
            let pause = EventPayload::SessionPaused {
                interrupted: false,
                after_failures,
                cost_unknown,
            };
            self.log.record(pause).await?;
            return Ok(());
        }
        // Asked after the pause, because the end is final and a paused limit can still be raised.
        if progress.turns_used_up() {
            return Ok(self.end(EndReason::TurnLimit).await?);
        }
        if progress.cost_limit_reached() {
            return Ok(self.end(EndReason::BudgetLimit).await?);
        }
        match progress.next_speaker(&self.log.session) {
            FloorDecision::Speak(agent) => self.get_ready(agent).await,
            FloorDecision::WaitForUser => {
                self.log.send(Live::WaitingForUser);
                self.wait().await
            }
            FloorDecision::NobodyCanSpeak => Ok(self.end(EndReason::NotEnoughSpeakers).await?),
        }
    }

    /// Waits for the user or the clock, whichever comes first.
    async fn wait(&mut self) -> Result<(), Halt> {
        let time = self.next_look();
        let next = tokio::select! {
            command = self.inbox.recv() => Next::Command(command),
            () = sleep(time) => Next::LookAtTheTime,
        };
        match next {
            Next::Command(Some(command)) => self.handle(command, false).await,
            Next::Command(None) => Err(Halt::NobodyLeft),
            _ => Ok(()), // the caller looks at the time
        }
    }

    /// Waits for something that has to be done before a turn. The user and the clock are still heard, and
    /// nobody is speaking. `None` if the conversation does not go on, and then the work is dropped.
    pub(crate) async fn wait_for<T>(
        &mut self,
        work: impl Future<Output = T>,
    ) -> Result<Option<T>, Halt> {
        let mut work = std::pin::pin!(work);
        loop {
            let time = self.next_look();
            tokio::select! {
                biased;
                command = self.inbox.recv() => match command {
                    None => return Err(Halt::NobodyLeft),
                    Some(command) => self.handle(command, false).await?,
                },
                done = &mut work => return Ok(Some(done)),
                () = sleep(time) => {
                    self.look_at_the_time().await?;
                }
            }
            if self.log.session.status != SessionStatus::Running {
                return Ok(None);
            }
        }
    }

    /// `found` are the places in files that fit to what was said last, if they are not read whole.
    pub(crate) async fn take_turn(&mut self, agent: AgentId, found: &[Place]) -> Result<(), Halt> {
        let turn = self.log.record(EventPayload::TurnStarted { agent }).await?;
        let (request, given) = self.request(agent, found);
        // Starting and resuming made sure that every agent has a provider.
        let mut items = attempts(self.providers[&agent].clone(), request);
        let mut reply = Reply {
            given,
            ..Reply::default()
        };
        let mut was_too_long = false;
        let mut grace_ends: Option<Instant> = None;

        let end = loop {
            let time = self.next_look();
            // With `biased`, the first one that is ready wins, so Stop is never kept waiting by a
            // model that talks fast.
            let next = tokio::select! {
                biased;
                command = self.inbox.recv() => Next::Command(command),
                () = sleep_until(grace_ends.unwrap_or_else(Instant::now)), if grace_ends.is_some() => {
                    Next::GraceIsOver
                }
                item = items.next() => Next::Item(item),
                () = sleep(time), if grace_ends.is_none() => Next::LookAtTheTime,
            };
            match next {
                Next::Command(None) => return Err(Halt::NobodyLeft),
                Next::Command(Some(command)) => self.handle(command, true).await?,
                Next::GraceIsOver => break TurnEnd::CutOff,
                Next::Item(Some(TurnItem::Finished(reason))) => break TurnEnd::Finished(reason),
                Next::Item(Some(TurnItem::Failed(why))) => break TurnEnd::Failed(why),
                // The service counts more than Hobha does. With half of it, it should fit (CTX-04).
                Next::Item(Some(TurnItem::TooLong(_))) if !was_too_long => {
                    was_too_long = true;
                    self.room.read_less(agent);
                    let request;
                    (request, reply.given) = self.request(agent, found);
                    items = attempts(self.providers[&agent].clone(), request);
                }
                Next::Item(Some(TurnItem::TooLong(why))) => break TurnEnd::Failed(why),
                Next::Item(Some(item)) => self.hear(agent, turn, &mut reply, item),
                Next::Item(None) => break TurnEnd::Failed("the model gave no answer".into()),
                Next::LookAtTheTime => {
                    if self.look_at_the_time().await? {
                        let seconds = self.log.progress.settings.last_speaker_seconds;
                        grace_ends = Some(Instant::now() + Duration::from_secs(seconds.into()));
                    }
                }
            }
            if self.stop_now {
                break TurnEnd::CutOff;
            }
        };
        drop(items); // cancels the request, if it is still open
        if self.stop_now && self.log.session.status == SessionStatus::Running {
            self.end(EndReason::UserStopped).await?;
        }
        self.save_reply(agent, turn, reply, end).await?;
        for payload in std::mem::take(&mut self.meanwhile) {
            self.log.record(payload).await?;
        }
        Ok(())
    }

    fn hear(&self, agent: AgentId, turn: Seq, reply: &mut Reply, item: TurnItem) {
        reply.is_summary |= matches!(item, TurnItem::Summary(_));
        match item {
            TurnItem::Text(text) => {
                reply.text.push_str(&text);
                self.log.send(Live::Text { agent, turn, text });
            }
            TurnItem::Thought(text) | TurnItem::Summary(text) => {
                reply.thought.push_str(&text);
                self.log.send(Live::Thought { agent, turn, text });
            }
            TurnItem::Data(data) => reply.data = Some(data),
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
                self.log.send(Live::Retrying {
                    agent,
                    turn,
                    seconds: wait.as_secs_f64().ceil() as u64,
                    rate_limit,
                    why,
                });
            }
            TurnItem::Finished(_) | TurnItem::Failed(_) | TurnItem::TooLong(_) => {}
        }
    }

    /// The message, or the reason why there is none, comes last, because it closes the turn.
    async fn save_reply(
        &mut self,
        agent: AgentId,
        turn: Seq,
        reply: Reply,
        end: TurnEnd,
    ) -> Result<(), Halt> {
        if !reply.thought.is_empty() {
            let thought = if reply.is_summary {
                Thought::Summary(reply.thought)
            } else {
                Thought::Raw(reply.thought)
            };
            self.log
                .record(EventPayload::ThoughtRecorded {
                    agent,
                    turn,
                    thought,
                })
                .await?;
        }
        for usage in reply.usage {
            let model = self.model(agent);
            self.record_usage(Some(agent), model, usage).await?;
        }
        let nothing_said = reply.text.trim().is_empty();
        let sources = named_sources(&reply.text, &reply.given, &self.log.events);
        let cancelled = |reason| EventPayload::TurnCancelled {
            agent,
            turn,
            reason: Some(reason),
        };
        // Data of half a reply would be refused.
        let is_whole = matches!(end, TurnEnd::Finished(StopReason::Finished));
        if let Some(data) = reply.data.filter(|_| is_whole) {
            let thought = Thought::ProviderData(data);
            self.log
                .record(EventPayload::ThoughtRecorded {
                    agent,
                    turn,
                    thought,
                })
                .await?;
        }
        let last = match end {
            TurnEnd::Failed(why) => cancelled(CancelReason::Failed(why)),
            TurnEnd::CutOff if nothing_said => cancelled(CancelReason::Stopped),
            TurnEnd::CutOff | TurnEnd::Finished(StopReason::TooLong | StopReason::Filtered) => {
                message(Author::Agent(agent), reply.text, None, true, sources)
            }
            TurnEnd::Finished(_) => message(Author::Agent(agent), reply.text, None, false, sources),
        };
        self.log.record(last).await?;
        Ok(())
    }

    /// `agent` is `None` for a summary, which is for everyone.
    pub(crate) async fn record_usage(
        &mut self,
        agent: Option<AgentId>,
        model: String,
        usage: Usage,
    ) -> Result<(), StoreError> {
        let usage = EventPayload::UsageRecorded {
            agent,
            model,
            input_tokens: usage.input_tokens,
            cached_input_tokens: usage.cached_input_tokens,
            stored_input_tokens: usage.stored_input_tokens,
            output_tokens: usage.output_tokens,
            cost_micros: usage.cost_micros,
        };
        self.log.record(usage).await?;
        Ok(())
    }

    async fn handle(&mut self, command: Command, in_turn: bool) -> Result<(), Halt> {
        let result = match command.request {
            Request::Control(request) => self.control(request, in_turn).await,
            Request::Say { text, to } => self.say(&text, to, in_turn).await,
            Request::Pick(agent) => self.pick(agent, in_turn).await,
            Request::Change(setting) => self.change(setting).await,
            Request::Leave => return Err(Halt::NobodyLeft), // it waits until the inbox closes
        };
        // Sending fails when the asker has stopped waiting, which is fine.
        match result {
            Err(Refused::Store(error)) => {
                let _ = command.answer.send(Err(Refused::Halted));
                Err(Halt::Store(error))
            }
            other => {
                let _ = command.answer.send(other);
                Ok(())
            }
        }
    }

    async fn control(&mut self, request: Control, in_turn: bool) -> Result<(), Refused> {
        let (kind, status) = (self.log.session.kind, self.log.session.status);
        let outcome = control(kind, status, request)?;
        match request {
            // Also while the last speaker is finishing: Stop does not wait for that.
            Control::End if in_turn => self.stop_now = true,
            Control::Pause if in_turn => self.pause_after_turn = true,
            Control::Resume => self.pause_after_turn = false,
            _ => {}
        }
        if in_turn || outcome == Outcome::AlreadyThere {
            return Ok(());
        }
        let payload = match request {
            Control::Start | Control::Resume => {
                if self
                    .time_left()
                    .is_some_and(|left| left <= TimeDelta::zero())
                {
                    return Err(Refused::LimitReached);
                }
                self.providers = self.connect.connect(&self.log.setup).await;
                let mut seats = self.log.session.seats.iter();
                if let Some(seat) = seats.find(|seat| !self.providers.contains_key(&seat.id)) {
                    return Err(Refused::NoProvider(seat.id));
                }
                self.room.forget_sizes();
                self.choose_writer(&*self.connect.clone()).await?;
                if self.log.progress.settings.cost_limit_micros.is_some() {
                    self.check_costs_are_known()?;
                }
                if request == Control::Start {
                    EventPayload::SessionStarted {}
                } else {
                    EventPayload::SessionResumed {}
                }
            }
            Control::Pause => EventPayload::SessionPaused {
                interrupted: false,
                after_failures: false,
                cost_unknown: false,
            },
            Control::End => return Ok(self.end(EndReason::UserStopped).await?),
        };
        self.log.record(payload).await?;
        Ok(())
    }

    async fn say(&mut self, text: &str, to: Option<AgentId>, in_turn: bool) -> Result<(), Refused> {
        self.check_open(false)?;
        if !self.log.progress.settings.user_takes_part {
            return Err(Refused::UserIsObserving);
        }
        let text = text.replace('\0', ""); // Postgres refuses this invisible character
        if text.trim().is_empty() {
            return Err(Refused::EmptyMessage);
        }
        if let Some(agent) = to {
            self.check_can_speak(agent)?;
        }
        let message = message(Author::User, text, to, false, Vec::new());
        self.record_after_turn(message, in_turn).await
    }

    async fn pick(&mut self, agent: AgentId, in_turn: bool) -> Result<(), Refused> {
        self.check_open(false)?;
        self.check_can_speak(agent)?;
        let picked = EventPayload::SpeakerPicked { agent };
        self.record_after_turn(picked, in_turn).await
    }

    fn check_can_speak(&self, agent: AgentId) -> Result<(), Refused> {
        match self.log.session.seat(agent) {
            Some(seat) if seat.can_speak() => Ok(()),
            _ => Err(Refused::AgentCannotAnswer),
        }
    }

    async fn record_after_turn(
        &mut self,
        payload: EventPayload,
        in_turn: bool,
    ) -> Result<(), Refused> {
        if in_turn {
            self.meanwhile.push(payload);
        } else {
            self.log.record(payload).await?;
        }
        Ok(())
    }

    async fn change(&mut self, setting: Setting) -> Result<(), Refused> {
        self.check_open(true)?;
        match setting {
            Setting::UserTakesPart(takes_part) => {
                if !enough_speakers(&self.log.session.seats, takes_part) {
                    return Err(Refused::Setup(SetupRefused::NotEnoughSpeakers));
                }
            }
            Setting::TimeLimit(Some(limit)) => {
                if self.log.progress.time_until(limit, self.log.now()) <= TimeDelta::zero() {
                    return Err(Refused::LimitReached);
                }
            }
            Setting::TurnLimit(Some(limit)) => {
                if limit <= self.log.progress.turns {
                    return Err(Refused::LimitReached);
                }
            }
            Setting::CostLimitMicros(Some(limit)) => {
                self.check_costs_are_known()?;
                if limit <= self.log.progress.cost_micros {
                    return Err(Refused::LimitReached);
                }
            }
            Setting::TimeLimit(None)
            | Setting::TurnLimit(None)
            | Setting::CostLimitMicros(None)
            | Setting::LastSpeakerSeconds(_)
            | Setting::FloorPolicy(_)
            | Setting::WaitingCounts(_)
            | Setting::ThinkingOffAll(_) => {}
        }
        self.log
            .record(EventPayload::SettingChanged(setting))
            .await?;
        if matches!(setting, Setting::TimeLimit(_)) {
            self.announced_end = None;
        }
        Ok(())
    }

    /// Would a cost limit count everything (RUN-09)? Before the first start and after opening, it is not
    /// known yet how to reach the models. Then this is asked again at the start.
    fn check_costs_are_known(&self) -> Result<(), Refused> {
        if self.log.progress.cost_unknown {
            return Err(Refused::CostNotKnown);
        }
        for agent in &self.log.setup.agents {
            let provider = self.providers.get(&agent.id);
            if provider.is_some_and(|provider| !provider.price_is_known(&agent.model)) {
                return Err(Refused::PriceNotKnown {
                    agent: Some(agent.id),
                    model: agent.model.clone(),
                });
            }
        }
        if let Some((provider, model)) = &self.room.writer
            && !provider.price_is_known(model)
        {
            return Err(Refused::PriceNotKnown {
                agent: None,
                model: model.clone(),
            });
        }
        Ok(())
    }

    fn check_open(&self, draft_is_fine: bool) -> Result<(), Refused> {
        match self.log.session.status {
            SessionStatus::Draft if !draft_is_fine => Err(Refused::NotStarted),
            SessionStatus::Draft | SessionStatus::Running | SessionStatus::Paused => Ok(()),
            SessionStatus::Ending | SessionStatus::Ended => Err(Refused::Over),
        }
    }

    async fn end(&mut self, reason: EndReason) -> Result<(), StoreError> {
        let mut events = vec![EventPayload::SessionEnding { reason }];
        // Nobody is left to finish speaking. While it was `ending` it would count as running, and
        // another conversation may be running now (HIST-05).
        if self.log.session.status == SessionStatus::Paused {
            events.push(EventPayload::SessionEnded {});
        }
        self.log.record_together(events).await
    }

    /// Warns when the end is near, and ends the conversation when the time is up. Says whether it did.
    async fn look_at_the_time(&mut self) -> Result<bool, Halt> {
        let Some(left) = self.time_before_end() else {
            return Ok(false);
        };
        if left <= TimeDelta::zero() {
            self.end(EndReason::TimeLimit).await?;
            return Ok(true);
        }
        if left <= self.warning() && !self.has_warned() {
            self.announced_end = Some(self.log.now() + left);
            let seconds_left = whole_seconds(left);
            self.log
                .record(EventPayload::TimeWarning { seconds_left })
                .await?;
        }
        Ok(false)
    }

    /// How long nothing can happen on account of the time.
    fn next_look(&self) -> Duration {
        let Some(left) = self.time_before_end() else {
            return LONGEST_SLEEP;
        };
        // While waiting for the user the time left may not change, however long that takes.
        let progress = &self.log.progress;
        let is_duration = matches!(
            progress.settings.time_limit,
            Some(TimeLimit::RunningSeconds(_))
        );
        if is_duration && progress.clock_stands_still() {
            return LONGEST_SLEEP;
        }
        let next = if self.has_warned() {
            left
        } else {
            left - self.warning()
        };
        next.to_std().unwrap_or_default().min(LONGEST_SLEEP)
    }

    fn warning(&self) -> TimeDelta {
        if self.log.session.status == SessionStatus::Paused {
            WARNING_WHILE_PAUSED
        } else {
            WARNING
        }
    }

    fn has_warned(&self) -> bool {
        if self.log.session.status == SessionStatus::Paused {
            return self.announced_end.is_some();
        }
        // This one is for the agents, who can read any earlier warning.
        let warned_at = self.log.progress.warned_at;
        warned_at.is_some_and(|seconds| TimeDelta::seconds(seconds.into()) <= WARNING)
    }

    fn time_left(&self) -> Option<TimeDelta> {
        let limit = self.log.progress.settings.time_limit?;
        Some(self.log.progress.time_until(limit, self.log.now()))
    }

    /// The time until the limit ends the conversation, or `None` if it will not.
    fn time_before_end(&self) -> Option<TimeDelta> {
        let left = self.time_left()?;
        match (
            self.log.session.status,
            self.log.progress.settings.time_limit?,
        ) {
            (SessionStatus::Running, _) => Some(left),
            // The time may have passed while the app was closed or the computer slept. The user still
            // gets a warning first, and time to choose a later limit.
            (SessionStatus::Paused, TimeLimit::Until(_)) => Some(match self.announced_end {
                Some(end) => end - self.log.now(),
                None => left.max(WARNING_WHILE_PAUSED),
            }),
            _ => None,
        }
    }

    fn request(&self, agent: AgentId, found: &[Place]) -> (ChatRequest, Vec<Source>) {
        let log = &self.log;
        let settings: &Settings = &log.progress.settings;
        let own = self.setup_of(agent).map(|agent| agent.thinking);
        let budget = self.room.budget(agent);
        let files = match self.files_for(budget) {
            Files::Found(_) => Files::Found(found),
            other => other,
        };
        let prompt = build_prompt(&log.setup, &log.session, &log.events, agent, budget, files);
        let request = ChatRequest {
            model: self.model(agent),
            messages: prompt.messages,
            // Read again for each turn, so a change counts from the next one on (THK-05).
            thinking: match own.unwrap_or_default() {
                _ if settings.thinking_off_all => hobha_llm::Thinking::Off,
                Thinking::Usual => hobha_llm::Thinking::Usual,
                Thinking::Off => hobha_llm::Thinking::Off,
                Thinking::Low => hobha_llm::Thinking::Low,
                Thinking::Medium => hobha_llm::Thinking::Medium,
                Thinking::High => hobha_llm::Thinking::High,
            },
            // Thinking would count towards it, so a short limit could leave no answer. The prompt
            // asks for short turns instead.
            max_output_tokens: None,
        };
        (request, prompt.sources)
    }

    pub(crate) fn model(&self, agent: AgentId) -> String {
        let setup = self.setup_of(agent);
        setup.map_or_else(String::new, |agent| agent.model.clone())
    }

    pub(crate) fn setup_of(&self, agent: AgentId) -> Option<&NewAgent> {
        let mut agents = self.log.setup.agents.iter();
        agents.find(|other| other.id == agent)
    }
}

fn message(
    author: Author,
    text: String,
    to: Option<AgentId>,
    cut_off: bool,
    sources: Vec<Source>,
) -> EventPayload {
    EventPayload::MessageCommitted {
        author,
        text,
        to,
        replying_to: None,
        cut_off,
        sources,
    }
}

/// Rounded up, so that a warning never says 0.
fn whole_seconds(time: TimeDelta) -> u32 {
    let seconds = (time.num_milliseconds() + 999) / 1000;
    u32::try_from(seconds).unwrap_or(u32::MAX)
}
