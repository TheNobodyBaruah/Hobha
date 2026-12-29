use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use hobha_domain::{Speed, Voice};
use hobha_voice::{LocalVoices, Speech, SpeechSynth, VoiceProblem};
use tokio::time::sleep;

/// Stands in for the voices on this computer. Everything it says is one tenth of a second long.
#[derive(Default)]
pub struct PretendVoices {
    pub are_here: AtomicBool,
    pub are_broken: AtomicBool,
    /// Who said what, in this order.
    pub said: Mutex<Vec<(Voice, String)>>,
    /// How fast the last one was.
    pub speed: Mutex<Speed>,
}

impl PretendVoices {
    /// Some that were downloaded before.
    #[must_use]
    pub fn here() -> PretendVoices {
        PretendVoices {
            are_here: AtomicBool::new(true),
            ..PretendVoices::default()
        }
    }

    /// Each voice has a sound of its own, so that a test can tell them apart.
    #[must_use]
    pub fn sound(voice: Voice) -> Vec<f32> {
        vec![0.1 + voice as u8 as f32 / 100.0; hobha_voice::RATE / 10]
    }

    fn check(&self) -> Result<(), VoiceProblem> {
        if self.are_broken.load(Ordering::Relaxed) {
            return Err(VoiceProblem {
                message: "The pretend voices are broken.",
                details: "a test wanted it".into(),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl SpeechSynth for PretendVoices {
    async fn speak(&self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, VoiceProblem> {
        self.said.lock().unwrap().push((voice, text.to_owned()));
        *self.speed.lock().unwrap() = speed;
        sleep(Duration::from_millis(100)).await;
        self.check()?;
        Ok(Speech {
            sound: PretendVoices::sound(voice),
            unspoken: Vec::new(),
        })
    }
}

#[async_trait]
impl LocalVoices for PretendVoices {
    fn size(&self) -> u64 {
        100
    }

    fn are_here(&self) -> bool {
        self.are_here.load(Ordering::Relaxed)
    }

    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), VoiceProblem> {
        so_far(50);
        sleep(Duration::from_millis(300)).await;
        self.check()?;
        self.are_here.store(true, Ordering::Relaxed);
        Ok(())
    }
}
