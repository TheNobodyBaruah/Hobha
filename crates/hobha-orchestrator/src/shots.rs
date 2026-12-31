//! Firing at another agent (PRD section 7.9).
//!
//! `fire_at` is offered to a model like a tool, because that is how models can act at all. But it is an action of
//! the conversation: it needs no grant, `hobha-tools` does not know it, and the rules are in `hobha-domain`.

use std::sync::atomic::Ordering;

use hobha_domain::{
    AgentId, Author, EventPayload, SessionStatus, ShotRefused, check_shot, check_user_shot,
    may_fire, one_line,
};
use hobha_llm::{ToolCall, ToolSpec};
use hobha_store::StoreError;
use serde_json::{Value, json};

use crate::Refused;
use crate::actor::Actor;
use crate::known::Known;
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

impl Known {
    /// The action, if this agent could hit anybody now (ELM-02).
    pub(crate) fn action_of(&self, agent: AgentId) -> Option<ToolSpec> {
        let (rules, rounds) = (&self.setup.settings.shots, self.progress.rounds);
        let may = may_fire(&self.session, rules, rounds, agent);
        may.is_ok().then(about)
    }
}

impl Actor {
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

    /// The user fires (ELM-14). If this is allowed now, the shot is saved as soon as nobody speaks. It takes the place of
    /// one that still waits.
    pub(crate) fn take_aim(&mut self, target: AgentId, reason: &str) -> Result<(), Refused> {
        if self.is_aftertalk() {
            return Err(Refused::NotInAftertalk);
        }
        self.check_open(false)?;
        let session = &self.log.session;
        if session.status == SessionStatus::Paused {
            return Err(Refused::Paused);
        }
        if session.seat(target).is_none() {
            return Err(Refused::UnknownAgent);
        }
        let rules = &self.log.setup.settings.shots;
        check_user_shot(session, rules, target).map_err(|why| match why {
            ShotRefused::RuleOff => Refused::UserMayNotFire,
            _ => Refused::AgentIsOut,
        })?;
        self.users_shot = Some(Shot {
            target,
            reason: shorten(one_line(reason)),
        });
        self.shot_waits.store(true, Ordering::Release);
        Ok(())
    }

    /// The shot of the user does not wait any more, for whatever reason.
    pub(crate) fn forget_shot(&mut self) {
        self.users_shot = None;
        self.shot_waits.store(false, Ordering::Release);
    }

    /// Has the user fired at the agent that has the turn? Then it says nothing more.
    pub(crate) fn speaker_is_hit(&self) -> bool {
        let speaker = self.log.progress.open_turn.map(|(agent, _)| agent);
        speaker.is_some() && speaker == self.users_shot.as_ref().map(|shot| shot.target)
    }

    /// Saves the shot of the user, if there is one, and says whether it did. It is checked once more, because an agent
    /// may have fired meanwhile. If it is not possible any more, it has no effect.
    pub(crate) async fn fire_for_the_user(&mut self) -> Result<bool, StoreError> {
        let Some(Shot { target, reason }) = self.users_shot.take() else {
            return Ok(false);
        };
        let rules = &self.log.setup.settings.shots;
        if check_user_shot(&self.log.session, rules, target).is_err() {
            self.forget_shot();
            return Ok(false);
        }
        self.log
            .record(EventPayload::ShotFired {
                shooter: Author::User,
                target,
                reason,
            })
            .await?;
        self.forget_shot(); // only now, because it is saved
        self.scene_begins(Author::User, target);
        Ok(true)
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
