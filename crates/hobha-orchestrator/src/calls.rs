//! What an agent does with its tools during a turn (PRD section 7.5).
//!
//! There is one way to a tool: `GrantPolicy::check` gives a permission for one call, and the toolbox takes it.
//! Whatever a model writes, it is checked here at the last moment, right before the tool runs.

use std::pin::pin;
use std::time::Duration;

use hobha_context::{asking_size, result_size, room_for_result, shorten_result};
use hobha_domain::{
    AgentId, DecidedBy, EventPayload, GrantMode, Seq, SessionStatus, Source, WhyNoTools,
};
use hobha_llm::{StopReason, ToolCall, ToolSpec};
use hobha_tools::{Answer, Mode, Output, Question, Toolbox};
use tokio::time::{Instant, sleep_until};

use crate::Refused;
use crate::actor::{Actor, Halt};
use crate::known::Known;
use crate::room::Room;
use crate::shots::FIRE_AT;
use crate::turn::{Reply, ReplyEnd, Turn, Waited};

/// How long the user has to answer. After that it counts as a no (TOOL-02).
const TIME_TO_ANSWER: Duration = Duration::from_secs(120);

const FORBIDDEN: &str = "You may not use this tool any more.";

/// What came of one call.
enum Called {
    Gave(Output),
    /// The tool was used, and says why it did not work.
    Failed(String),
    /// It was not used. The text is for the agent.
    Refused(&'static str),
    CutOff,
}

/// Is there a permission now?
enum Permission {
    Yes(hobha_tools::Granted),
    No(&'static str),
    CutOff,
}

impl Room {
    /// The tools that this agent's model is told about in its next turn. Those that are denied are not among
    /// them (TOOL-04), and neither are those that have no use yet. Firing comes last, if it is possible now.
    pub(crate) fn tools_of(&self, known: &Known, agent: AgentId) -> Vec<ToolSpec> {
        if self.cannot_use_tools.contains(&agent) {
            return Vec::new();
        }
        let toolbox = self.toolboxes.get(&agent);
        let allowed = toolbox
            .into_iter()
            .flat_map(Toolbox::all)
            .filter(|tool| tool.name != FIRE_AT)
            .filter(|tool| known.policy.mode(&agent, &tool.name) != Mode::Deny)
            .filter(|tool| {
                let (setup, events) = (&known.setup, &known.events);
                self.tools.has_a_use(&tool.name, setup, events)
            });
        allowed
            .map(|tool| ToolSpec {
                name: tool.name.clone(),
                description: tool.description.clone(),
                input: tool.input.clone(),
            })
            .chain(known.action_of(agent))
            .collect()
    }
}

impl Actor {
    /// Tells the user once in a conversation, not in every turn. But once more for another model (AFT-07).
    pub(crate) async fn say_tools_are_left_out(
        &mut self,
        agent: AgentId,
        why: WhyNoTools,
    ) -> Result<(), Halt> {
        let payload = EventPayload::ToolsLeftOut { agent, why };
        let mut of_this_model = self.log.events.iter().rev().take_while(|event| {
            let payload = &event.payload;
            !matches!(payload, EventPayload::ModelChanged { .. })
        });
        if !of_this_model.any(|event| event.payload == payload) {
            self.log.record(payload).await?;
        }
        Ok(())
    }

    /// Does what the model asked for, one call after the other. If the turn is over after that, it says how it
    /// ended. A shot that is allowed ends it: what was asked for before it is still done, and nothing after it
    /// (ELM-05).
    pub(crate) async fn use_tools(
        &mut self,
        turn: &mut Turn,
        reply: &mut Reply,
    ) -> Result<Option<ReplyEnd>, Halt> {
        let mut calls = std::mem::take(&mut reply.calls);
        let Some(place) = self.first_shot(turn, &calls) else {
            let done = self.use_these(turn, reply, calls).await?;
            return Ok((!done).then_some(ReplyEnd::CutOff));
        };
        let mut from_shot = calls.split_off(place);
        // What it said becomes its message, so it must not be saved with the calls before the shot.
        let mut words = std::mem::take(&mut reply.text);
        if let Some(end) = reply.before_calls.get(place) {
            words.truncate(*end);
        }
        reply.data = None; // it belongs to a call that gets no answer
        let done = calls.is_empty() || self.use_these(turn, reply, calls).await?;
        reply.text = words;
        if !done {
            return Ok(Some(ReplyEnd::CutOff));
        }
        // Asked again, because the time may have run out meanwhile.
        let end = match self.aim(turn.agent, &from_shot[0].input) {
            Ok(shot) => {
                from_shot.remove(0); // the event about the shot says all there is to say
                reply.too_late = Some("This came after the shot, so it was not done.");
                ReplyEnd::Fires(shot)
            }
            Err(why) if reply.text.trim().is_empty() => {
                let events = self.calls_too_late(turn, from_shot, why, 0);
                self.log.record_together(events).await?;
                return Ok(None); // it is asked for its last words
            }
            Err(why) => {
                reply.too_late = Some(why);
                ReplyEnd::Finished(StopReason::Finished)
            }
        };
        reply.calls = from_shot;
        Ok(Some(end))
    }

    /// Says `false` if the turn was cut off.
    async fn use_these(
        &mut self,
        turn: &mut Turn,
        reply: &mut Reply,
        calls: Vec<ToolCall>,
    ) -> Result<bool, Halt> {
        let budget = self.room.budget(turn.agent);
        let data = reply.data.as_ref();
        turn.used += asking_size(budget, turn.used, &reply.text, &calls, data);
        // Together, because a step without all of its calls could not be shown to the model again.
        let mut events = self.what_it_took(turn, reply);
        let mut seq = Seq(self.log.session.last_seq.0 + events.len() as u64);
        for call in &calls {
            events.push(EventPayload::ToolCallRequested {
                agent: turn.agent,
                turn: turn.began,
                tool: call.name.clone(),
                input: call.input.clone(),
                id: call.id.clone(),
                step: turn.step,
                said: std::mem::take(&mut reply.text), // only the first one has it
                too_late: false,
            });
        }
        self.log.record_together(events).await?;
        for call in calls {
            seq = seq.next();
            let called = self.one_call(turn, seq, &call).await?;
            if !self.save_result(turn, seq, called).await? {
                return Ok(false);
            }
        }
        turn.step += 1;
        Ok(true)
    }

    async fn one_call(
        &mut self,
        turn: &mut Turn,
        seq: Seq,
        call: &ToolCall,
    ) -> Result<Called, Halt> {
        let has_to_answer = self.room.has_to_answer(&self.log, turn);
        turn.calls += 1;
        let no_shot = self.why_no_shot(turn, call, has_to_answer);
        if let Some(why) = no_shot.or_else(|| why_not(turn, call, has_to_answer)) {
            return Ok(Called::Refused(why));
        }
        let answer = self
            .log
            .policy
            .check(&turn.agent, &call.name, call.input.clone());
        let granted = match answer {
            Answer::Granted(granted) => granted,
            Answer::Refused => return Ok(Called::Refused(FORBIDDEN)),
            Answer::Ask(question) => match self.ask_user(turn.agent, seq, question).await? {
                Permission::Yes(granted) => granted,
                Permission::No(why) => return Ok(Called::Refused(why)),
                Permission::CutOff => return Ok(Called::CutOff),
            },
        };
        let toolbox = self.room.toolboxes.get(&turn.agent);
        let toolbox: Toolbox = toolbox.cloned().unwrap_or_default();
        // Pinned in one place, so that it can be waited for again and again. Leaving this function drops it,
        // and that stops the tool.
        let mut work = pin!(toolbox.run(granted));
        loop {
            match self.wait_in_turn(work.as_mut()).await? {
                Waited::Done(Ok(output)) => return Ok(Called::Gave(output)),
                Waited::Done(Err(error)) => return Ok(Called::Failed(error.to_string())),
                Waited::CutOff => return Ok(Called::CutOff),
                Waited::GoOn => {
                    if self.log.policy.mode(&turn.agent, &call.name) == Mode::Deny {
                        let why = "The user has forbidden this meanwhile, so it was stopped.";
                        return Ok(Called::Failed(why.into()));
                    }
                }
            }
        }
    }

    /// For the log: what a model asked for although it had to answer (TOOL-09). Nothing of this is done.
    pub(crate) fn calls_too_late(
        &self,
        turn: &Turn,
        calls: Vec<ToolCall>,
        why: &'static str,
        before: usize,
    ) -> Vec<EventPayload> {
        let mut seq = Seq(self.log.session.last_seq.0 + before as u64);
        let mut events = Vec::new();
        for call in calls {
            seq = seq.next();
            let output = why_not(turn, &call, Some(why)).unwrap_or(why).into();
            events.push(EventPayload::ToolCallRequested {
                agent: turn.agent,
                turn: turn.began,
                tool: call.name,
                input: call.input,
                id: call.id,
                step: turn.step,
                said: String::new(),
                too_late: true,
            });
            events.push(EventPayload::ToolCallFinished {
                agent: turn.agent,
                call: seq,
                output,
                failed: true,
                refused: true,
                sources: Vec::new(),
            });
            seq = seq.next();
        }
        events
    }

    /// Asks the user whether this call may run (TOOL-02).
    async fn ask_user(
        &mut self,
        agent: AgentId,
        call: Seq,
        question: Question<AgentId>,
    ) -> Result<Permission, Halt> {
        let asked = EventPayload::ToolApprovalAsked { agent, call };
        self.log.record(asked).await?;
        self.said_yes = false;
        let end = Instant::now() + TIME_TO_ANSWER;
        loop {
            let waited = self.wait_in_turn(sleep_until(end)).await?;
            if let Waited::CutOff = waited {
                return Ok(Permission::CutOff);
            }
            if self.log.progress.open_question.is_none() {
                break; // the user has answered, and that is saved already
            }
            let (by, why) = match waited {
                Waited::Done(()) => (
                    DecidedBy::NoAnswer,
                    "The user did not answer, so this was not done.",
                ),
                _ if self.log.session.status != SessionStatus::Running => {
                    (DecidedBy::TimeUp, "The time is up. Answer now.")
                }
                _ => continue,
            };
            self.decide(agent, call, false, by).await?;
            return Ok(Permission::No(why));
        }
        if !self.said_yes {
            return Ok(Permission::No("The user did not allow this."));
        }
        Ok(match self.log.policy.user_said_yes(question) {
            Some(granted) => Permission::Yes(granted),
            None => Permission::No(FORBIDDEN),
        })
    }

    async fn decide(
        &mut self,
        agent: AgentId,
        call: Seq,
        approved: bool,
        by: DecidedBy,
    ) -> Result<(), Halt> {
        self.log
            .record(EventPayload::ToolApprovalDecided {
                agent,
                call,
                approved,
                by,
            })
            .await?;
        self.said_yes = approved;
        Ok(())
    }

    /// Says `false` if there is nothing to save, because the turn was cut off.
    async fn save_result(
        &mut self,
        turn: &mut Turn,
        seq: Seq,
        called: Called,
    ) -> Result<bool, Halt> {
        let refused = matches!(called, Called::Refused(_));
        let failed = refused || matches!(called, Called::Failed(_));
        let output = match called {
            Called::CutOff => return Ok(false),
            Called::Gave(output) => output,
            Called::Failed(why) => Output::text(why),
            Called::Refused(why) => Output::text(why.into()),
        };
        let text = output.text.replace('\0', ""); // Postgres refuses this invisible character
        let text = if refused {
            text
        } else {
            let room = room_for_result(self.room.budget(turn.agent), turn.used);
            shorten_result(&text, room.unwrap_or_default())
        };
        turn.used += result_size(&text);
        // Only what the agent can still see. It must not name a place that was cut out.
        let shown = output
            .places
            .into_iter()
            .filter(|place| text.contains(&format!("[{}] \"", place.number)));
        let mut sources: Vec<Source> = Vec::new();
        for place in shown {
            if !sources.iter().any(|source| source.number == place.number) {
                sources.push(Source {
                    number: place.number,
                    name: place.name,
                    page: place.page,
                });
            }
        }
        self.log
            .record(EventPayload::ToolCallFinished {
                agent: turn.agent,
                call: seq,
                output: text,
                failed,
                refused,
                sources,
            })
            .await?;
        Ok(true)
    }

    /// The user's answer to an open question. Anything else is refused, such as an answer that comes too late
    /// or twice.
    pub(crate) async fn approve(&mut self, call: Seq, yes: bool) -> Result<(), Refused> {
        let agent = match self.open_question() {
            Some((agent, open, _)) if open == call => agent,
            _ => return Err(Refused::NotAsked),
        };
        self.answer(agent, call, yes, DecidedBy::User).await
    }

    /// TOOL-02. It counts at once, because every call is checked right before it runs.
    pub(crate) async fn grant(
        &mut self,
        agent: AgentId,
        tool: String,
        mode: GrantMode,
    ) -> Result<(), Refused> {
        self.check_open(true)?;
        if self.log.setup_of(agent).is_none() {
            return Err(Refused::UnknownAgent);
        }
        if !self.room.knows_tool(&tool) {
            return Err(Refused::UnknownTool);
        }
        let changed = EventPayload::GrantChanged {
            agent,
            tool: tool.clone(),
            mode,
        };
        self.log.record(changed).await?;
        if mode != GrantMode::Ask
            && let Some((asking, call, about)) = self.open_question()
            && (asking, about) == (agent, tool)
        {
            let yes = mode == GrantMode::Allow;
            self.answer(agent, call, yes, DecidedBy::NewGrant).await?;
        }
        Ok(())
    }

    async fn answer(
        &mut self,
        agent: AgentId,
        call: Seq,
        yes: bool,
        by: DecidedBy,
    ) -> Result<(), Refused> {
        match self.decide(agent, call, yes, by).await {
            Err(Halt::Store(error)) => Err(Refused::Store(error)),
            _ => Ok(()),
        }
    }

    /// Who asks, for which call, and for which tool.
    fn open_question(&self) -> Option<(AgentId, Seq, String)> {
        let open = self.log.progress.open_question?;
        let mut events = self.log.events.iter().rev();
        let asked = events.find(|event| event.seq == open)?;
        match &asked.payload {
            EventPayload::ToolCallRequested { agent, tool, .. } => {
                Some((*agent, open, tool.clone()))
            }
            _ => None,
        }
    }
}

/// What speaks against a call before its grant is even looked at.
fn why_not(
    turn: &Turn,
    call: &ToolCall,
    has_to_answer: Option<&'static str>,
) -> Option<&'static str> {
    if turn.tools.iter().any(|tool| tool.name == call.name) {
        has_to_answer
    } else {
        Some("You have no tool with this name.")
    }
}
