//! Firing at another agent (PRD section 7.9).
//!
//! `fire_at` is offered to a model like a tool, because that is how models can act at all. But it is an action of
//! the conversation: it needs no grant, `hobha-tools` does not know it, and the rules are in `hobha-domain`.

use hobha_domain::{AgentId, ShotRefused, check_shot, enough_speakers, may_fire, one_line};
use hobha_llm::{ToolCall, ToolSpec};
use serde_json::{Value, json};

use crate::actor::Actor;
use crate::turn::Turn;

/// The name of the action. No tool may have it.
pub const FIRE_AT: &str = "fire_at";
/// The most characters of a reason. It stays in every prompt until the end, and in no summary.
const LONGEST_REASON: usize = 300;

/// A shot that is allowed now.
pub(crate) struct Shot {
    pub target: AgentId,
    pub reason: String,
}

/// What a model is told. It is the same for everyone and every time, because nothing at the beginning of a
/// request may change (CTX-06). It says what the action does, and does not talk anybody into it (ELM-02).
fn about() -> ToolSpec {
    ToolSpec {
        name: FIRE_AT.into(),
        description:
            "Removes one other agent from this conversation for good. You will not speak again \
             either until it is over. You never have to use this. To say something, just answer \
             without it."
                .into(),
        input: json!({
            "type": "object",
            "properties": {
                "target": { "type": "string", "description": "The name of the agent." },
                "reason": {
                    "type": "string",
                    "description": "Why, in one sentence. The user and the other agents will read it.",
                },
            },
            "required": ["target", "reason"],
        }),
    }
}

impl Actor {
    /// The action, if this agent could hit anybody now (ELM-02).
    pub(crate) fn action_of(&self, agent: AgentId) -> Option<ToolSpec> {
        let (rules, rounds) = (&self.log.setup.settings.shots, self.log.progress.rounds);
        let may = may_fire(&self.log.session, rules, rounds, agent);
        may.is_ok().then(about)
    }

    /// Is this a shot that is allowed now? If not, the text is for the agent (ELM-03).
    pub(crate) fn aim(&self, shooter: AgentId, input: &Value) -> Result<Shot, &'static str> {
        let (rules, rounds) = (&self.log.setup.settings.shots, self.log.progress.rounds);
        let session = &self.log.session;
        may_fire(session, rules, rounds, shooter).map_err(ShotRefused::words)?;
        let text = |name: &str| one_line(input[name].as_str().unwrap_or_default());
        let (target, reason) = (text("target").to_lowercase(), text("reason"));
        if target.is_empty() || reason.is_empty() {
            return Err("This needs the name of an agent and a reason.");
        }
        let mut agents = self.log.setup.agents.iter();
        let target = agents
            .find(|agent| one_line(&agent.name).to_lowercase() == target)
            .ok_or(ShotRefused::TargetNotAvailable.words())?
            .id;
        check_shot(session, rules, rounds, shooter, target).map_err(ShotRefused::words)?;
        Ok(Shot {
            target,
            reason: shorten(reason),
        })
    }

    /// Which of these calls is a shot that is allowed now? Only the first one counts (ELM-05).
    pub(crate) fn first_shot(&self, turn: &Turn, calls: &[ToolCall]) -> Option<usize> {
        if !turn.tools.iter().any(|tool| tool.name == FIRE_AT) {
            return None;
        }
        calls
            .iter()
            .position(|call| call.name == FIRE_AT && self.aim(turn.agent, &call.input).is_ok())
    }

    /// Why a call of this action has no effect. `None` if it is another tool, or nobody may know of the action
    /// (ELM-01).
    pub(crate) fn why_no_shot(
        &self,
        turn: &Turn,
        call: &ToolCall,
        has_to_answer: Option<&'static str>,
    ) -> Option<&'static str> {
        if call.name != FIRE_AT || !self.log.setup.settings.shots.enabled {
            return None;
        }
        let refused = self.aim(turn.agent, &call.input).err();
        has_to_answer
            .or(refused)
            .or(Some("This is not possible now."))
    }

    /// ELM-09.
    pub(crate) fn too_few_speakers(&self) -> bool {
        let takes_part = self.log.progress.settings.user_takes_part;
        !enough_speakers(&self.log.session.seats, takes_part)
    }
}

fn shorten(reason: String) -> String {
    if reason.chars().count() <= LONGEST_REASON {
        return reason;
    }
    let mut short: String = reason.chars().take(LONGEST_REASON).collect();
    short.push('…');
    short
}
