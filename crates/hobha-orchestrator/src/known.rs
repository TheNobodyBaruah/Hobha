//! What is known of a conversation: its events, and the state they add up to.
//!
//! It can be copied and taken further, to see what comes next if nothing else happens. That is how the next turn is
//! prepared while somebody still speaks (VOI-04).

use hobha_context::{Before, Story};
use hobha_domain::{
    AgentId, EndReason, Event, EventPayload, FloorDecision, GrantMode, Progress, ReplayError,
    Session, SessionStatus, Thinking, enough_speakers,
};
use hobha_store::{NewAgent, NewSession};
use hobha_tools::{GrantPolicy, Mode};

/// RUN-10.
const FAILURES_BEFORE_PAUSE: u32 = 3;

#[derive(Clone)]
pub struct Known {
    /// With another model, if the user has chosen one in an after-talk (AFT-07).
    pub setup: NewSession,
    /// Only for an after-talk: the conversation it follows. Nothing is ever added to that (AFT-04).
    pub before: Option<Before>,
    pub events: Vec<Event>,
    pub session: Session,
    pub progress: Progress,
    /// Who may use which tool now.
    pub policy: GrantPolicy<AgentId>,
}

/// What a running conversation does when nobody is speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comes {
    Pause {
        after_failures: bool,
        cost_unknown: bool,
    },
    End(EndReason),
    Turn(AgentId),
    WaitForUser,
}

impl Known {
    /// Everything that a prompt or a summary is made of.
    pub fn story(&self) -> Story<'_> {
        Story {
            setup: &self.setup,
            session: &self.session,
            events: &self.events,
            before: self.before.as_ref(),
        }
    }

    pub fn setup_of(&self, agent: AgentId) -> Option<&NewAgent> {
        let mut agents = self.setup.agents.iter();
        agents.find(|other| other.id == agent)
    }

    pub fn model(&self, agent: AgentId) -> String {
        let setup = self.setup_of(agent);
        setup.map_or_else(String::new, |agent| agent.model.clone())
    }

    /// Read again for each turn, so a change counts from the next one on (THK-05).
    pub fn thinking(&self, agent: AgentId) -> hobha_llm::Thinking {
        let own = self.setup_of(agent).map(|agent| agent.thinking);
        match own.unwrap_or_default() {
            _ if self.progress.settings.thinking_off_all => hobha_llm::Thinking::Off,
            Thinking::Usual => hobha_llm::Thinking::Usual,
            Thinking::Off => hobha_llm::Thinking::Off,
            Thinking::Low => hobha_llm::Thinking::Low,
            Thinking::Medium => hobha_llm::Thinking::Medium,
            Thinking::High => hobha_llm::Thinking::High,
        }
    }

    /// `user_pauses` if they have pressed Pause during the last turn.
    pub fn what_comes(&self, user_pauses: bool) -> Comes {
        let progress = &self.progress;
        let after_failures = progress.failed_in_a_row >= FAILURES_BEFORE_PAUSE;
        let cost_unknown = progress.cost_limit_fails();
        if user_pauses || after_failures || cost_unknown {
            return Comes::Pause {
                after_failures,
                cost_unknown,
            };
        }
        // Asked after the pause, because the end is final. Until then a limit can still be raised, and the user can
        // still join the last agent.
        if self.too_few_speakers() {
            return Comes::End(EndReason::NotEnoughSpeakers);
        }
        if progress.turns_used_up() {
            return Comes::End(EndReason::TurnLimit);
        }
        if progress.cost_limit_reached() {
            return Comes::End(EndReason::BudgetLimit);
        }
        match progress.next_speaker(&self.session) {
            FloorDecision::Speak(agent) => Comes::Turn(agent),
            FloorDecision::WaitForUser => Comes::WaitForUser,
            FloorDecision::NobodyCanSpeak => Comes::End(EndReason::NotEnoughSpeakers),
        }
    }

    /// ELM-09.
    fn too_few_speakers(&self) -> bool {
        let takes_part = self.progress.settings.user_takes_part;
        !enough_speakers(&self.session.seats, takes_part)
    }

    pub fn take_in(&mut self, event: Event) -> Result<(), ReplayError> {
        self.session.apply(&event)?;
        self.progress.apply(&self.session, &event);
        take_in_grant(&mut self.policy, &event.payload);
        self.setup.take_in(&event.payload);
        self.events.push(event);
        Ok(())
    }

    /// As it will be once this has happened, and nothing else. Nothing is saved. `None` if it is not possible.
    pub fn after(mut self, payloads: impl IntoIterator<Item = EventPayload>) -> Option<Known> {
        for payload in payloads {
            let event = Event {
                session: self.session.id,
                seq: self.session.last_seq.next(),
                at: self.events.last()?.at,
                payload,
            };
            self.take_in(event).ok()?;
        }
        (self.session.status == SessionStatus::Running).then_some(self)
    }
}

pub fn take_in_grant(policy: &mut GrantPolicy<AgentId>, payload: &EventPayload) {
    if let EventPayload::GrantChanged { agent, tool, mode } = payload {
        policy.set(*agent, tool, permission(*mode));
    }
}

/// `hobha-tools` does not know Hobha's own types, so that other projects can use it.
pub fn permission(mode: GrantMode) -> Mode {
    match mode {
        GrantMode::Allow => Mode::Allow,
        GrantMode::Ask => Mode::Ask,
        GrantMode::Deny => Mode::Deny,
    }
}
