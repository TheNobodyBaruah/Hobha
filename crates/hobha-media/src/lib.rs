//! Audio mixing, window capture, ffmpeg and YouTube.
//!
//! The sound (D9): [`Mixer`] adds everything up and knows no device, `effects` makes the sounds of a shot, `speech` fits
//! voices to the mixer, and [`Player`] plays them on this computer.
//!
//! A recording (REC-01): [`WindowCapture`] takes pictures of the window, [`Seen`] decides which of them may be shown, a
//! [`Tape`] is what the recording hears of the mixer's sounds, and the [`Recorder`] gives all of it to [`Ffmpeg`].

mod device;
mod effects;
mod feed;
mod ffmpeg;
mod fit;
mod flv;
mod late;
#[cfg(target_os = "macos")]
mod mac;
mod mixer;
mod player;
mod recorder;
mod rtmp;
// Hobha cannot take pictures of its window on Linux yet, so only the tests use all of these two there.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod seen;
mod sender;
mod speech;
mod steady;
mod tape;
mod target;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod window;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use hobha_domain::{Avatar, SessionId};

pub use effects::{Side, scene, side_of, user_side};
pub use ffmpeg::Ffmpeg;
pub use mixer::{Frame, Mixer, Of, RATE};
pub use player::Player;
pub use recorder::{
    Filing, FreeSpace, OnAir, PICTURE_DELAY, RecordProblem, RecordWindow, Recorded, Recorder,
    Recording, Running, Stream, Streaming, Target, Why, disk, time_left,
};
pub use seen::{Picture, Seen};
pub use sender::{Dial, Encrypted, Health, Link, Wire};
pub use speech::VOICE_RATE;
pub use tape::Tape;
pub use target::{BadAddress, StreamAddress, StreamKey};
pub use window::{AppWindow, CaptureProblem, Shown, Watching, WindowCapture};

/// If somebody panicked while they had it, a few numbers may be wrong. That is no reason to go silent for good.
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who fires in the scene of a shot (ELM-07, ELM-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shooter {
    /// With the blaster, and a bolt of its own element.
    Agent(Avatar),
    /// With the laser.
    User,
}

/// The scene of a shot, as it is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// The conversation it belongs to. Silence is asked for one conversation at a time.
    pub session: SessionId,
    pub shooter: Shooter,
    pub from: Side,
    pub to: Side,
}

/// A part of what somebody says in a conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Spoken {
    pub session: SessionId,
    /// Where the speaker sits (VOI-05).
    pub from: Side,
    /// With [`VOICE_RATE`] moments in a second.
    pub sound: Vec<f32>,
}

/// What the user chose (VOI-06, VOI-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loudness {
    /// From 0 to 100.
    pub volume: u8,
    pub muted: bool,
    pub effects: bool,
}

/// What can be heard from Hobha. Nothing here waits for the sound device, and nothing here can fail.
pub trait Speakers: Send + Sync {
    /// Plays the scene of a shot that begins now.
    fn play(&self, scene: Scene);

    /// Plays a voice that the user tries out, once, instead of the last one that is still heard. `sound` has
    /// [`VOICE_RATE`] moments in a second.
    fn try_voice(&self, sound: Vec<f32>);

    /// Somebody at the table says something. `begins` is called when that is heard, or would be heard if there were a
    /// sound device or no "Mute". It is not called if the speech was silenced before.
    fn say(&self, spoken: Spoken, begins: Box<dyn FnOnce() + Send>);

    /// Nothing more of this conversation is heard.
    fn silence(&self, session: SessionId);

    fn set(&self, loudness: Loudness);

    /// Records what is heard of this conversation from `started` on, whatever the volume, "Mute" and the sound device do.
    /// The sound comes `delay` later than it was, because the picture does so too.
    fn record(&self, session: SessionId, started: Instant, delay: Duration) -> Tape;
}

/// For tests, and for Hobha without its window.
#[derive(Debug, Clone, Copy, Default)]
pub struct Silent;

impl Speakers for Silent {
    fn play(&self, _: Scene) {}

    fn try_voice(&self, _: Vec<f32>) {}

    fn say(&self, _: Spoken, begins: Box<dyn FnOnce() + Send>) {
        begins();
    }

    fn silence(&self, _: SessionId) {}

    fn set(&self, _: Loudness) {}

    fn record(&self, session: SessionId, started: Instant, delay: Duration) -> Tape {
        Mixer::default().record(session, started, delay)
    }
}
