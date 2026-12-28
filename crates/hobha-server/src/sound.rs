//! What is heard of the conversations (VOI-13).

use std::sync::Arc;

use hobha_domain::{AgentId, Author, SessionId};
use hobha_media::{Loudness, Scene, Shooter, Side, Speakers, side_of, user_side};
use hobha_orchestrator::Sound;
use hobha_store::{AppSettings, NewSession};

/// Tells the speakers who fires at whom, and from which seat. They do not know agents.
pub struct Heard(pub Arc<dyn Speakers>);

impl Sound for Heard {
    fn shot(&self, setup: &NewSession, shooter: Author, target: AgentId) {
        let seat = |id| setup.agents.iter().position(|agent| agent.id == id);
        // Everybody keeps their seat, also those who are out.
        let side = |seat| side_of(seat, setup.agents.len());
        let (shooter, from) = match shooter {
            Author::User => (Shooter::User, user_side()),
            Author::Agent(id) => {
                let Some(seat) = seat(id) else {
                    return;
                };
                (Shooter::Agent(setup.agents[seat].avatar), side(seat))
            }
        };
        self.0.play(Scene {
            session: setup.id,
            shooter,
            from,
            to: seat(target).map_or(Side(0.0), side),
        });
    }

    fn silence(&self, id: SessionId) {
        self.0.silence(id);
    }
}

pub fn chosen(settings: &AppSettings) -> Loudness {
    Loudness {
        volume: settings.volume,
        muted: settings.muted,
        effects: settings.sound_effects,
    }
}
