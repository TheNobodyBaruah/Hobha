//! What is heard of the conversations (VOI-13).

use std::sync::{Arc, Mutex};

use hobha_domain::{AgentId, Author, SessionId};
use hobha_media::{Loudness, Scene, Shooter, Side, Speakers, Spoken, side_of, user_side};
use hobha_orchestrator::{Chair, Sound};
use hobha_store::{AppSettings, NewSession};
use tokio::sync::oneshot;

/// Tells the speakers who fires at whom, and from which seat. They do not know agents.
pub struct Heard {
    speakers: Arc<dyn Speakers>,
    /// The conversation that may speak now.
    speaks: Mutex<Option<SessionId>>,
}

impl Heard {
    pub fn new(speakers: Arc<dyn Speakers>) -> Heard {
        Heard {
            speakers,
            speaks: Mutex::default(),
        }
    }

    pub fn somebody_speaks(&self) -> bool {
        self.speaks.lock().unwrap().is_some()
    }
}

impl Sound for Heard {
    fn say(&self, chair: Chair, sound: Vec<f32>) -> oneshot::Receiver<()> {
        let (tell, told) = oneshot::channel();
        let spoken = Spoken {
            session: chair.session,
            from: side_of(chair.number, chair.of),
            sound,
        };
        let begins = move || {
            let _ = tell.send(()); // the turn may be over already
        };
        self.speakers.say(spoken, Box::new(begins));
        told
    }

    fn may_speak(&self, id: SessionId) -> bool {
        *self.speaks.lock().unwrap().get_or_insert(id) == id
    }

    fn has_spoken(&self, id: SessionId) {
        let mut speaks = self.speaks.lock().unwrap();
        if *speaks == Some(id) {
            *speaks = None;
        }
    }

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
        self.speakers.play(Scene {
            session: setup.id,
            shooter,
            from,
            to: seat(target).map_or(Side(0.0), side),
        });
    }

    fn silence(&self, id: SessionId) {
        self.speakers.silence(id);
    }
}

pub fn chosen(settings: &AppSettings) -> Loudness {
    Loudness {
        volume: settings.volume,
        muted: settings.muted,
        effects: settings.sound_effects,
    }
}

#[cfg(test)]
mod tests {
    use hobha_media::Silent;

    use super::*;

    #[test]
    fn voi_01_only_one_conversation_speaks_at_a_time() {
        let heard = Heard::new(Arc::new(Silent));
        let [first, second] = [1, 2].map(|n| SessionId(uuid::Uuid::from_u128(n)));
        assert!(heard.may_speak(first) && heard.may_speak(first));
        assert!(!heard.may_speak(second));
        heard.has_spoken(second); // it did not speak, so this changes nothing
        assert!(!heard.may_speak(second) && heard.somebody_speaks());
        heard.has_spoken(first);
        assert!(!heard.somebody_speaks());
        assert!(heard.may_speak(second));
    }
}
