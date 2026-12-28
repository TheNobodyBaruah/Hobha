//! How far a conversation has come: whose turn it is, and how much time and how many turns are used.
//! Worked out from the events alone, so it is the same after a restart (decision D5).

use std::collections::{HashMap, HashSet, VecDeque};

use chrono::{DateTime, TimeDelta, Utc};

use crate::{
    AgentId, Author, CancelReason, Event, EventPayload, FloorPolicy, ReplayError, Seat, Seq,
    Session, SessionKind, SessionStatus, Setting, Settings, TimeLimit, after_restart,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub settings: Settings,
    /// Every turn that began, including those that failed.
    pub turns: u32,
    /// A round is complete when every active agent has had a turn. The moderator does not count.
    pub rounds: u32,
    /// Turns that failed since the last one that worked.
    pub failed_in_a_row: u32,
    /// What all replies cost, as far as that is known, in millionths of a dollar.
    pub cost_micros: u64,
    /// The cost of at least one reply is not known.
    pub cost_unknown: bool,
    /// The turn going on now, named by the number of its `TurnStarted` event.
    pub open_turn: Option<(AgentId, Seq)>,
    /// The call of a tool that waits for the user's decision.
    pub open_question: Option<Seq>,
    /// The smallest number of seconds the last warning gave. A new time limit clears it.
    pub warned_at: Option<u32>,
    /// Agents the user spoke to or picked, who go first (RUN-02, RUN-04).
    asked: VecDeque<AgentId>,
    last_turn: HashMap<AgentId, Seq>,
    had_a_turn: HashSet<AgentId>,
    /// An agent has had a turn since the user last wrote.
    answered: bool,
    /// Time counted up to when the clock last stopped.
    ran_for: TimeDelta,
    /// `None` while the clock stands still.
    running_since: Option<DateTime<Utc>>,
    last_event: Option<DateTime<Utc>>,
}

/// Who gets the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorDecision {
    Speak(AgentId),
    /// It is the user's go: only one agent is left with them (the owner's decision), or they pick who
    /// speaks (RUN-02).
    WaitForUser,
    NobodyCanSpeak,
}

impl Progress {
    #[must_use]
    pub fn new(settings: Settings) -> Progress {
        Progress {
            settings,
            turns: 0,
            rounds: 0,
            failed_in_a_row: 0,
            cost_micros: 0,
            cost_unknown: false,
            open_turn: None,
            open_question: None,
            warned_at: None,
            asked: VecDeque::new(),
            last_turn: HashMap::new(),
            had_a_turn: HashSet::new(),
            answered: false,
            ran_for: TimeDelta::zero(),
            running_since: None,
            last_event: None,
        }
    }

    /// Rebuilds the state from all of a conversation's events, oldest first. `settings` are those it
    /// began with.
    pub fn replay(
        settings: Settings,
        events: &[Event],
    ) -> Result<(Session, Progress), ReplayError> {
        let (first, rest) = events.split_at(events.len().min(1));
        let mut session = Session::replay(first)?;
        let mut progress = Progress::new(settings);
        // There the user has the first word.
        progress.answered = session.kind == SessionKind::Aftertalk;
        for event in rest {
            session.apply(event)?;
            progress.apply(&session, event);
        }
        Ok((session, progress))
    }

    /// Takes in one event. `session` must already have taken it in.
    pub fn apply(&mut self, session: &Session, event: &Event) {
        match &event.payload {
            EventPayload::SessionResumed {} => self.failed_in_a_row = 0,
            EventPayload::SessionPaused { interrupted, .. } => {
                // After a crash this event is written much later, when the app starts again. The
                // conversation was last seen running at the event before it.
                let until = if *interrupted { self.last_event } else { None };
                self.stop_counting(until.unwrap_or(event.at));
            }
            EventPayload::TurnStarted { agent, .. } => {
                self.turns += 1;
                self.open_turn = Some((*agent, event.seq));
            }
            EventPayload::TurnCancelled { agent, reason, .. } => match reason {
                Some(CancelReason::Interrupted) => {
                    self.open_turn = None;
                    self.open_question = None;
                }
                Some(CancelReason::Failed(_)) => {
                    self.failed_in_a_row += 1;
                    self.finish_turn(*agent, event.seq);
                }
                Some(CancelReason::Fired) => {
                    self.failed_in_a_row = 0;
                    self.finish_turn(*agent, event.seq);
                }
                Some(CancelReason::Stopped) | None => self.finish_turn(*agent, event.seq),
            },
            EventPayload::MessageCommitted {
                author: Author::Agent(agent),
                ..
            } => {
                self.failed_in_a_row = 0;
                self.finish_turn(*agent, event.seq);
            }
            EventPayload::MessageCommitted {
                author: Author::User,
                to,
                ..
            } => {
                self.answered = false;
                if let Some(agent) = to {
                    self.ask(*agent);
                }
            }
            EventPayload::SpeakerPicked { agent } => self.ask(*agent),
            EventPayload::ToolApprovalAsked { call, .. } => self.open_question = Some(*call),
            EventPayload::ToolApprovalDecided { .. } => self.open_question = None,
            EventPayload::TimeWarning { seconds_left } => self.warned_at = Some(*seconds_left),
            EventPayload::SettingChanged(setting) => {
                self.settings.change(*setting);
                if matches!(setting, Setting::TimeLimit(_)) {
                    self.warned_at = None;
                }
            }
            EventPayload::UsageRecorded { cost_micros, .. } => match cost_micros {
                Some(cost) => self.cost_micros += cost,
                None => self.cost_unknown = true,
            },
            EventPayload::SessionCreated { .. }
            | EventPayload::SessionStarted {}
            | EventPayload::SessionEnding { .. }
            | EventPayload::SessionEnded {}
            | EventPayload::ThoughtRecorded { .. }
            | EventPayload::ToolCallRequested { .. }
            | EventPayload::ToolCallFinished { .. }
            | EventPayload::GrantChanged { .. }
            | EventPayload::ToolsLeftOut { .. }
            | EventPayload::SummaryCreated { .. }
            | EventPayload::MessagesLeftOut { .. }
            | EventPayload::ToldTheRest {}
            | EventPayload::ModelChanged { .. }
            | EventPayload::ShotFired { .. } => {} // `next_speaker` looks at who can still speak
        }
        self.last_event = Some(event.at);
        self.count_round(session);
        if self.time_counts(session) {
            self.running_since.get_or_insert(event.at);
        } else {
            self.stop_counting(event.at);
        }
    }

    /// Does time count from here until the next event?
    fn time_counts(&self, session: &Session) -> bool {
        let is_waiting = || match self.open_turn {
            None => self.next_speaker(session) == FloorDecision::WaitForUser,
            Some(_) => self.open_question.is_some(),
        };
        session.status == SessionStatus::Running && (self.settings.waiting_counts || !is_waiting())
    }

    /// Whoever the user asked or picked goes first. Then round robin takes whoever has waited longest.
    /// At the start nobody has spoken, so the first round follows the seats.
    #[must_use]
    pub fn next_speaker(&self, session: &Session) -> FloorDecision {
        let can_speak: Vec<AgentId> = session
            .seats
            .iter()
            .filter(|seat| seat.can_speak())
            .map(|seat| seat.id)
            .collect();
        if let Some(agent) = self.asked.iter().find(|agent| can_speak.contains(agent)) {
            return FloorDecision::Speak(*agent);
        }
        let waited_longest = can_speak
            .iter()
            .min_by_key(|agent| self.last_turn.get(agent));
        let Some(agent) = waited_longest else {
            return FloorDecision::NobodyCanSpeak;
        };
        let users_go = can_speak.len() == 1 && self.settings.user_takes_part && self.answered;
        if users_go || self.settings.floor_policy == FloorPolicy::UserPicks {
            return FloorDecision::WaitForUser;
        }
        FloorDecision::Speak(*agent)
    }

    /// How long the conversation has been running, without its pauses. If the user wants, also without
    /// the time spent waiting for them.
    #[must_use]
    pub fn running_time(&self, now: DateTime<Utc>) -> TimeDelta {
        let since = |start: DateTime<Utc>| (now - start).max(TimeDelta::zero());
        self.ran_for + self.running_since.map_or(TimeDelta::zero(), since)
    }

    #[must_use]
    pub fn clock_stands_still(&self) -> bool {
        self.running_since.is_none()
    }

    /// The time until `limit`, which is below zero once it has passed.
    #[must_use]
    pub fn time_until(&self, limit: TimeLimit, now: DateTime<Utc>) -> TimeDelta {
        match limit {
            TimeLimit::RunningSeconds(seconds) => {
                TimeDelta::seconds(seconds.into()) - self.running_time(now)
            }
            TimeLimit::Until(end) => end - now,
        }
    }

    #[must_use]
    pub fn turns_used_up(&self) -> bool {
        self.settings
            .turn_limit
            .is_some_and(|limit| self.turns >= limit)
    }

    #[must_use]
    pub fn cost_limit_reached(&self) -> bool {
        let limit = self.settings.cost_limit_micros;
        limit.is_some_and(|limit| self.cost_micros >= limit)
    }

    /// There is a cost limit, but it does not count everything.
    #[must_use]
    pub fn cost_limit_fails(&self) -> bool {
        self.settings.cost_limit_micros.is_some() && self.cost_unknown
    }

    fn ask(&mut self, agent: AgentId) {
        if !self.asked.contains(&agent) {
            self.asked.push_back(agent);
        }
    }

    fn finish_turn(&mut self, agent: AgentId, seq: Seq) {
        self.open_turn = None;
        self.open_question = None;
        self.answered = true;
        self.asked.retain(|asked| *asked != agent);
        self.last_turn.insert(agent, seq);
        self.had_a_turn.insert(agent);
    }

    /// Also asked after a shot, because the last agent to be waited for may be the one that was shot.
    fn count_round(&mut self, session: &Session) {
        let mut in_the_game = session.seats.iter().filter(|seat| seat.in_the_game());
        let all_had_a_turn = in_the_game.all(|seat: &Seat| self.had_a_turn.contains(&seat.id));
        if self.open_turn.is_none() && all_had_a_turn && !self.had_a_turn.is_empty() {
            self.rounds += 1;
            self.had_a_turn.clear();
        }
    }

    fn stop_counting(&mut self, at: DateTime<Utc>) {
        self.ran_for = self.running_time(at);
        self.running_since = None;
    }
}

/// What to save, in order, for a conversation that was cut short because the app closed or crashed.
/// Nothing if it was not running.
#[must_use]
pub fn interruption(session: &Session, progress: &Progress) -> Vec<EventPayload> {
    let Some(change) = after_restart(session.status) else {
        return Vec::new();
    };
    let cancelled = progress.open_turn.map(|(agent, turn)| {
        let reason = Some(CancelReason::Interrupted);
        EventPayload::TurnCancelled {
            agent,
            turn,
            reason,
        }
    });
    // The pause comes first, so that its time is counted from the last event before the crash.
    // Nothing may come after the end.
    let (first, last) = if session.status == SessionStatus::Ending {
        (cancelled, Some(change))
    } else {
        (Some(change), cancelled)
    };
    first.into_iter().chain(last).collect()
}
