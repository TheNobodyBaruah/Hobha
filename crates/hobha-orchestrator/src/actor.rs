//! The task that owns one running conversation.
//!
//! It waits for several things at once with `select!`: a request from the user, the next words from a
//! model, and the clock. `select!` drops whatever it was not waiting for in the end, so nothing is
//! saved inside it. Otherwise a save could be dropped halfway, and nobody would know whether it
//! happened.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use hobha_context::Before;
use hobha_domain::{
    AgentId, Author, Control, EndReason, EventPayload, FloorDecision, GrantMode, Outcome, Seat,
    Seq, SessionKind, SessionStatus, Setting, SetupRefused, TimeLimit, control, enough_speakers,
    interruption, model_name, was_told_the_rest,
};
use hobha_store::StoreError;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, sleep_until};
use uuid::Uuid;

use crate::aloud::Bill;
use crate::early::Early;
use crate::known::Comes;
use crate::log::Log;
use crate::prepare::Preparing;
use crate::room::Room;
use crate::shots::Shot;
use crate::{Connect, Live, Parts, Providers, Refused, Sound, Voices};

/// RUN-08: when agents are told to wrap up.
const WARNING: TimeDelta = TimeDelta::seconds(60);
/// A paused conversation with a clock-time limit warns the user earlier, and never ends without it
/// (the owner's decision).
const WARNING_WHILE_PAUSED: TimeDelta = TimeDelta::seconds(120);
/// ELM-07: how long nobody speaks after a shot, so that its scene can be seen. The page shows it in the same time
/// (`ui/src/stage/scene.ts`).
const SCENE: Duration = Duration::from_secs(4);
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
    /// The answer to the question whether this call may run (TOOL-02).
    Approve {
        call: Seq,
        yes: bool,
    },
    /// TOOL-02.
    Grant {
        agent: AgentId,
        tool: String,
        mode: GrantMode,
    },
    /// The user fires at an agent (ELM-14).
    Fire {
        target: AgentId,
        reason: String,
    },
    TakeBackShot,
    /// VOI-06.
    Skip {
        turn: Seq,
    },
    /// AFT-07.
    ChangeModel {
        provider: Uuid,
        model: String,
    },
    /// AFT-06.
    TellTheRest,
    /// The app is closing.
    Leave,
}

pub struct Actor {
    pub(crate) log: Log,
    connect: Arc<dyn Connect>,
    pub(crate) sound: Arc<dyn Sound>,
    pub(crate) voices: Arc<dyn Voices>,
    /// Is the turn that goes on now spoken aloud? The user can change it at any moment (VOI-06).
    pub(crate) speaks: bool,
    /// The model has finished, and its words are still being spoken. No clock cuts that off (Q4).
    pub(crate) only_speaks: bool,
    /// What the voices of the turns cost, until it is saved.
    pub(crate) bill: Bill,
    /// The same from prepared turns that were used or thrown away.
    pub(crate) adopted: Vec<Bill>,
    /// The next turn, while somebody still speaks (VOI-04).
    pub(crate) preparing: Option<Preparing>,
    /// A summary that will soon be needed (CTX-03).
    pub(crate) early: Option<Early>,
    /// It is not tried early again until one was made in the usual way.
    pub(crate) early_has_failed: bool,
    /// Until then nobody else begins to speak (VOI-05).
    pub(crate) breath_ends: Option<Instant>,
    /// How to reach every agent's model. Filled at each start and resume.
    pub(crate) providers: Providers,
    /// The same with a model that the user has just chosen, until its event is saved (AFT-07).
    new_providers: Option<Providers>,
    /// How often another model has taken over. Whatever was prepared for the last one is of no use then.
    takeovers: u32,
    /// How much each model reads, and what there is to read.
    pub(crate) room: Room,
    pub(crate) inbox: mpsc::Receiver<Command>,
    /// When the last warning said the conversation would end. `None` if there was none since it was
    /// opened, or since the limit changed.
    announced_end: Option<DateTime<Utc>>,
    /// Pause was pressed during a turn.
    pub(crate) pause_after_turn: bool,
    /// Stop was pressed during a turn.
    pub(crate) stop_now: bool,
    /// When the last speaker is cut off. `None` while there is still time.
    pub(crate) grace_ends: Option<Instant>,
    /// When the scene of the last shot is over. `None` if nobody has fired, or once that was waited for.
    scene_ends: Option<Instant>,
    /// The user has fired, and it is not saved yet (ELM-14). Only `go_on` saves it, at a moment when it is sure that the
    /// conversation is running and nobody is speaking.
    pub(crate) users_shot: Option<Shot>,
    /// For others to look at: whether there is one. It is true until the shot is saved, so that nobody can miss it between.
    pub(crate) shot_waits: Arc<AtomicBool>,
    /// What the last answer about a tool was.
    pub(crate) said_yes: bool,
    /// What the user wrote during a turn, and whom they picked. Saved after it, because the end of a
    /// turn crosses its agent off the list of those who go next.
    pub(crate) meanwhile: Vec<EventPayload>,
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
pub(crate) enum Next<T> {
    Command(Option<Command>),
    Done(T),
    LookAtTheTime,
    GraceIsOver,
}

impl Actor {
    pub fn new(log: Log, parts: Parts, inbox: mpsc::Receiver<Command>) -> Actor {
        Actor {
            announced_end: None,
            log,
            connect: parts.connect,
            sound: parts.sound,
            voices: parts.voices,
            speaks: false,
            only_speaks: false,
            bill: Bill::default(),
            adopted: Vec::new(),
            preparing: None,
            early: None,
            early_has_failed: false,
            breath_ends: None,
            providers: Providers::new(),
            new_providers: None,
            takeovers: 0,
            room: Room::new(parts.files, parts.tools),
            inbox,
            pause_after_turn: false,
            stop_now: false,
            grace_ends: None,
            scene_ends: None,
            users_shot: None,
            shot_waits: Arc::default(),
            said_yes: false,
            meanwhile: Vec::new(),
        }
    }

    pub async fn run(mut self) {
        let result = self.work().await;
        // However it stopped, and before anything else is saved.
        self.sound.silence(self.log.session.id);
        self.sound.has_spoken(self.log.session.id);
        let result = match result {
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
        self.throw_away().await?;
        self.save_early_summary().await?;
        self.early = None;
        let costs = self.voice_costs();
        self.log.record_together(costs).await?;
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
                    self.sound.has_spoken(self.log.session.id);
                    self.keep_only_what_is_complete().await?;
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
        // Before everything else, because the last shot can also end the conversation.
        if let Some(end) = self.scene_ends {
            // It stays if the user pauses meanwhile, so that the rest is waited for afterwards.
            if self.wait_for(sleep_until(end)).await?.is_some() {
                self.scene_ends = None;
            }
            return Ok(());
        }
        if self.fire_for_the_user().await? {
            return Ok(());
        }
        self.save_early_summary().await?;
        self.check_prepared(None).await?;
        match self.log.what_comes(self.pause_after_turn) {
            Comes::Pause {
                after_failures,
                cost_unknown,
            } => {
                self.pause_after_turn = false;
                let pause = EventPayload::SessionPaused {
                    interrupted: false,
                    after_failures,
                    cost_unknown,
                };
                self.log.record(pause).await?;
                Ok(())
            }
            Comes::End(reason) => Ok(self.end(reason).await?),
            Comes::Turn(agent) => self.get_ready(agent).await,
            Comes::WaitForUser => {
                self.log.send(Live::WaitingForUser);
                self.wait().await
            }
        }
    }

    /// ELM-07: somebody has just fired, and that is saved.
    pub(crate) fn scene_begins(&mut self, shooter: Author, target: AgentId) {
        self.sound.shot(&self.log.setup, shooter, target);
        self.scene_ends = Some(Instant::now() + SCENE);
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
            Next::Done(()) | Next::LookAtTheTime | Next::GraceIsOver => Ok(()), // the caller looks at the time
        }
    }

    /// Waits for something that has to be done before a turn. The user and the clock are still heard, and
    /// nobody is speaking. `None` if the conversation does not go on, or goes on with another model, or if the user has
    /// fired: the work may be for the one who was hit. Then the work is dropped.
    pub(crate) async fn wait_for<T>(
        &mut self,
        work: impl Future<Output = T>,
    ) -> Result<Option<T>, Halt> {
        let mut work = std::pin::pin!(work);
        let takeovers = self.takeovers;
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
            // During the scene of a shot, the next one waits for the end of that (ELM-14).
            let user_fires = self.users_shot.is_some() && self.scene_ends.is_none();
            let runs = self.log.session.status == SessionStatus::Running;
            if !runs || self.takeovers != takeovers || user_fires {
                return Ok(None);
            }
        }
    }

    pub(crate) async fn handle(&mut self, command: Command, in_turn: bool) -> Result<(), Halt> {
        let result = match command.request {
            Request::Control(request) => self.control(request, in_turn).await,
            Request::Say { text, to } => self.say(&text, to, in_turn).await,
            Request::Pick(agent) => self.pick(agent, in_turn).await,
            Request::Change(setting) => self.change(setting).await,
            Request::Approve { call, yes } => self.approve(call, yes).await,
            Request::Grant { agent, tool, mode } => self.grant(agent, tool, mode).await,
            Request::Fire { target, reason } => self.take_aim(target, &reason),
            Request::TakeBackShot => {
                self.forget_shot();
                Ok(())
            }
            Request::Skip { turn } => {
                self.skip(turn);
                Ok(())
            }
            Request::ChangeModel { provider, model } => {
                self.change_model(provider, &model, in_turn).await
            }
            Request::TellTheRest => self.tell_the_rest(in_turn).await,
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
        if request == Control::End && self.is_aftertalk() {
            return self.cut_off(in_turn).await;
        }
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
                self.get_connected().await?;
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

    /// Finds out how to reach the models, before a start and before going on.
    async fn get_connected(&mut self) -> Result<(), Refused> {
        if self
            .time_left()
            .is_some_and(|left| left <= TimeDelta::zero())
        {
            return Err(Refused::LimitReached);
        }
        self.providers = self.connect.connect(&self.log.setup).await;
        let mut seats = self.log.session.seats.iter();
        let missing = |seat: &&Seat| seat.can_speak() && !self.providers.contains_key(&seat.id);
        if let Some(seat) = seats.find(missing) {
            return Err(Refused::NoProvider(seat.id));
        }
        self.room.forget_sizes();
        self.early_has_failed = false; // the user may have repaired something
        if matches!(self.early, Some(Early::Asking(_))) {
            self.early = None; // it asks how much the writer reads, and that may be another one now
        }
        self.choose_writer(&*self.connect.clone()).await?;
        if self.log.progress.settings.cost_limit_micros.is_some() {
            self.check_costs_are_known()?;
        }
        Ok(())
    }

    pub(crate) fn is_aftertalk(&self) -> bool {
        self.log.session.kind == SessionKind::Aftertalk
    }

    /// Stop in an after-talk. Before a turn it pauses, because otherwise the agent would begin again. The next message
    /// goes on by itself.
    async fn cut_off(&mut self, in_turn: bool) -> Result<(), Refused> {
        if in_turn {
            self.stop_now = true;
            return Ok(());
        }
        let next = self.log.progress.next_speaker(&self.log.session);
        let will_speak = matches!(next, FloorDecision::Speak(_));
        if self.log.session.status == SessionStatus::Running && will_speak {
            let pause = EventPayload::SessionPaused {
                interrupted: false,
                after_failures: false,
                cost_unknown: false,
            };
            self.log.record(pause).await?;
        }
        Ok(())
    }

    /// AFT-07. A change during an answer waits for its end, because what that answer costs belongs to the last model.
    async fn change_model(
        &mut self,
        provider: Uuid,
        model: &str,
        in_turn: bool,
    ) -> Result<(), Refused> {
        if !self.is_aftertalk() {
            return Err(Refused::NotInAftertalk);
        }
        let model = model_name(model);
        if model.is_empty() {
            return Err(Refused::Setup(SetupRefused::NoModel));
        }
        let agent = self.log.setup.agents.first();
        let agent = agent.ok_or(Refused::UnknownAgent)?;
        let (id, is_the_same) = (
            agent.id,
            agent.provider == Some(provider) && agent.model == model,
        );
        let changed = EventPayload::ModelChanged {
            agent: id,
            provider,
            model,
        };
        let mut setup = self.log.setup.clone();
        setup.take_in(&changed);
        let providers = self.connect.connect(&setup).await;
        if !providers.contains_key(&id) {
            return Err(Refused::NoProvider(id));
        }
        // Only the last choice counts, if there were several during one answer.
        self.meanwhile
            .retain(|payload| !matches!(payload, EventPayload::ModelChanged { .. }));
        self.new_providers = None;
        if is_the_same {
            return Ok(());
        }
        self.new_providers = Some(providers);
        self.record_after_turn(changed, in_turn).await?;
        if !in_turn {
            self.meet_the_new_model().await?;
        }
        Ok(())
    }

    /// Once the choice is saved, everything that was known about the last model is forgotten.
    pub(crate) async fn meet_the_new_model(&mut self) -> Result<(), StoreError> {
        let Some(providers) = self.new_providers.take() else {
            return Ok(());
        };
        self.providers = providers;
        self.takeovers += 1;
        self.room.forget_sizes();
        self.choose_writer(&*self.connect.clone()).await
    }

    /// AFT-06. It works at any time, because no model is asked.
    async fn tell_the_rest(&mut self, in_turn: bool) -> Result<(), Refused> {
        let is_told = |payload: &EventPayload| *payload == EventPayload::ToldTheRest {};
        let has_a_rest = self.log.before.as_ref().is_some_and(Before::has_a_rest);
        if !has_a_rest || was_told_the_rest(&self.log.events) || self.meanwhile.iter().any(is_told)
        {
            return Err(Refused::NothingToTell);
        }
        self.record_after_turn(EventPayload::ToldTheRest {}, in_turn)
            .await
    }

    async fn say(&mut self, text: &str, to: Option<AgentId>, in_turn: bool) -> Result<(), Refused> {
        // There is nothing to press before writing in an after-talk.
        self.check_open(self.is_aftertalk())?;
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
        let message = EventPayload::MessageCommitted {
            author: Author::User,
            text,
            to,
            replying_to: None,
            cut_off: false,
            spoken_ms: 0,
            sources: Vec::new(),
        };
        if self.is_aftertalk() && self.log.session.status != SessionStatus::Running {
            let goes_on = match self.log.session.status {
                SessionStatus::Draft => EventPayload::SessionStarted {},
                _ => EventPayload::SessionResumed {},
            };
            self.get_connected().await?;
            return Ok(self.log.record_together(vec![goes_on, message]).await?);
        }
        self.record_after_turn(message, in_turn).await
    }

    async fn pick(&mut self, agent: AgentId, in_turn: bool) -> Result<(), Refused> {
        if self.is_aftertalk() {
            return Err(Refused::NotInAftertalk);
        }
        self.check_open(false)?;
        self.check_can_speak(agent)?;
        let picked = EventPayload::SpeakerPicked { agent };
        self.record_after_turn(picked, in_turn).await
    }

    pub(crate) fn check_can_speak(&self, agent: AgentId) -> Result<(), Refused> {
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
        if self.is_aftertalk() && !setting.fits_an_aftertalk() {
            return Err(Refused::NotInAftertalk);
        }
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
            Setting::Muted { agent, .. } if self.log.setup_of(agent).is_none() => {
                return Err(Refused::UnknownAgent);
            }
            Setting::TimeLimit(None)
            | Setting::TurnLimit(None)
            | Setting::CostLimitMicros(None)
            | Setting::LastSpeakerSeconds(_)
            | Setting::FloorPolicy(_)
            | Setting::WaitingCounts(_)
            | Setting::ThinkingOffAll(_)
            | Setting::Voices(_)
            | Setting::Muted { .. } => {}
        }
        self.log
            .record(EventPayload::SettingChanged(setting))
            .await?;
        if matches!(setting, Setting::TimeLimit(_)) {
            self.announced_end = None;
        }
        // Whoever is muted while speaking is silent at once.
        if let Setting::Muted { agent, muted: true } = setting
            && let Some((speaker, turn)) = self.log.progress.open_turn
            && speaker == agent
        {
            self.skip(turn);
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

    pub(crate) fn check_open(&self, draft_is_fine: bool) -> Result<(), Refused> {
        match self.log.session.status {
            SessionStatus::Draft if !draft_is_fine => Err(Refused::NotStarted),
            SessionStatus::Draft | SessionStatus::Running | SessionStatus::Paused => Ok(()),
            SessionStatus::Ending | SessionStatus::Ended => Err(Refused::Over),
        }
    }

    pub(crate) async fn end(&mut self, reason: EndReason) -> Result<(), StoreError> {
        // Not after saving, because that can take a moment (VOI-10). But the time does not silence the last speaker (Q4).
        let somebody_speaks = self.log.progress.open_turn.is_some();
        if !(reason == EndReason::TimeLimit && somebody_speaks) {
            self.sound.silence(self.log.session.id);
        }
        self.throw_away().await?;
        self.cancel_early().await?;
        let mut events = vec![EventPayload::SessionEnding { reason }];
        // Nobody is left to finish speaking. While it was `ending` it would count as running, and
        // another conversation may be running now (HIST-05).
        if self.log.session.status == SessionStatus::Paused {
            events.push(EventPayload::SessionEnded {});
        }
        self.log.record_together(events).await
    }

    /// Warns when the end is near, and ends the conversation when the time is up. Says whether it did.
    pub(crate) async fn look_at_the_time(&mut self) -> Result<bool, Halt> {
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
    pub(crate) fn next_look(&self) -> Duration {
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
}

/// Rounded up, so that a warning never says 0.
fn whole_seconds(time: TimeDelta) -> u32 {
    let seconds = (time.num_milliseconds() + 999) / 1000;
    u32::try_from(seconds).unwrap_or(u32::MAX)
}
