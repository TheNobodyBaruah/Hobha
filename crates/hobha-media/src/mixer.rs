//! Adds up everything that is heard now. It only calculates, so it can be tested without a sound device.

use std::sync::Arc;
use std::time::{Duration, Instant};

use hobha_domain::SessionId;

use crate::lock;
use crate::tape::{Tape, ToTape};

/// How many frames make one second.
pub const RATE: usize = 48_000;

/// One moment of sound: left and right, from -1 to 1.
pub type Frame = [f32; 2];

/// Everything gets louder or softer over this many seconds. A sudden change would make a click.
const FADE: f32 = 0.015;
pub(crate) const FADE_STEP: f32 = 1.0 / (FADE * RATE as f32);
/// From here on the limit begins to work.
const SOFT_FROM: f32 = 0.8;

/// What a sound belongs to. Whoever silences something says which sounds they mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// The scene of a shot in this conversation.
    Scene(SessionId),
    /// What an agent says in this conversation.
    Speech(SessionId),
    /// A voice that the user tries out.
    Sample,
}

/// A sound that was announced, and its frames as soon as they are calculated.
struct Clip {
    ticket: u64,
    of: Of,
    began: Instant,
    /// Shared with the recordings, which may still need them when nobody hears them any more.
    frames: Option<Arc<Vec<Frame>>>,
    /// The frame that comes next. `None` until it is heard on the device that is open now.
    next: Option<usize>,
    /// From 0 to 1. It rises at the beginning, and falls once the sound is to stop.
    level: f32,
    stops: bool,
}

impl Clip {
    /// Is there anything left to hear at this time?
    fn has_more(&self, now: Instant) -> bool {
        let lasts = |frames: &Arc<Vec<Frame>>| Duration::from_secs_f64(length(frames.len()));
        let is_over = |frames| now.saturating_duration_since(self.began) >= lasts(frames);
        !self.stops && !self.frames.as_ref().is_some_and(is_over)
    }
}

fn length(frames: usize) -> f64 {
    frames as f64 / RATE as f64
}

/// The sounds that play now, and how loud everything is.
pub struct Mixer {
    clips: Vec<Clip>,
    tickets: u64,
    /// How loud everything is now, and how loud it will be in a moment.
    gain: f32,
    wanted: f32,
    /// Those who record. They are told of each sound, and then follow a clock of their own.
    tapes: Vec<ToTape>,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer {
            clips: Vec::new(),
            tickets: 0,
            gain: 1.0,
            wanted: 1.0,
            tapes: Vec::new(),
        }
    }
}

impl Mixer {
    /// A sound that begins now. Its frames may come later, with [`Mixer::deliver`]. So it can be silenced
    /// while it is still being calculated.
    pub fn announce(&mut self, of: Of, began: Instant) -> u64 {
        self.tickets += 1;
        self.clips.push(Clip {
            ticket: self.tickets,
            of,
            began,
            frames: None,
            next: None,
            level: 0.0,
            stops: false,
        });
        self.tickets
    }

    /// Does nothing if the sound was silenced meanwhile.
    pub fn deliver(&mut self, ticket: u64, frames: Vec<Frame>) {
        self.give(ticket, frames, None);
    }

    /// The same for a sound that has not begun yet, and begins now. Nothing of a voice may be missing at its beginning.
    /// Says whether it begins, or was silenced meanwhile.
    pub fn begin(&mut self, ticket: u64, frames: Vec<Frame>, now: Instant) -> bool {
        self.give(ticket, frames, Some(now))
    }

    fn give(&mut self, ticket: u64, frames: Vec<Frame>, begins: Option<Instant>) -> bool {
        let Some(clip) = self.clips.iter_mut().find(|clip| clip.ticket == ticket) else {
            return false;
        };
        clip.began = begins.unwrap_or(clip.began);
        let frames = clip.frames.insert(Arc::new(frames));
        // A recording that has ended is forgotten here.
        self.tapes.retain(|tape| {
            let tape = tape.upgrade();
            if let Some(tape) = &tape {
                lock(tape).add(clip.of, clip.began, frames);
            }
            tape.is_some()
        });
        true
    }

    /// Records this conversation from `started` on. What is heard of it at that moment is in it as well. See [`Tape`].
    #[must_use]
    pub fn record(&mut self, session: SessionId, started: Instant, delay: Duration) -> Tape {
        let tape = Tape::new(session, started, delay);
        for clip in self.clips.iter().filter(|clip| !clip.stops) {
            if let Some(frames) = &clip.frames {
                lock(tape.kept()).add(clip.of, clip.began, frames);
            }
        }
        self.tapes.push(Arc::downgrade(tape.kept()));
        tape
    }

    /// Everything that `which` says yes to ends now, with a very short fade.
    pub fn silence(&mut self, which: impl Fn(Of) -> bool, now: Instant) {
        for tape in self.tapes.iter().filter_map(ToTape::upgrade) {
            lock(&tape).silence(&which, now);
        }
        for clip in &mut self.clips {
            clip.stops |= which(clip.of);
        }
        // What nobody has heard yet needs no fade.
        self.clips.retain(|clip| !clip.stops || clip.next.is_some());
    }

    /// `volume` goes from 0 to 100. Our ears hear steps in loudness as equal if the numbers grow faster and
    /// faster, so it is squared.
    pub fn set_volume(&mut self, volume: u8) {
        let part = f32::from(volume.min(100)) / 100.0;
        self.wanted = part * part;
    }

    /// Or did the user choose to hear nothing?
    #[must_use]
    pub fn can_be_heard(&self) -> bool {
        self.wanted > 0.0
    }

    /// Is something heard now, or soon?
    #[must_use]
    pub fn is_busy(&self, now: Instant) -> bool {
        self.can_be_heard() && self.clips.iter().any(|clip| clip.has_more(now))
    }

    /// Forgets what is over. `fill` does not do it, because giving memory back can take too long there.
    pub fn tidy(&mut self, now: Instant) {
        self.clips
            .retain(|clip| clip.has_more(now) || (clip.stops && clip.level > 0.0));
    }

    /// A device was opened. What is playing goes on where it would be by now, and not where it was heard last.
    pub fn catch_up(&mut self) {
        self.clips.retain(|clip| !clip.stops);
        for clip in &mut self.clips {
            clip.next = None;
            clip.level = 0.0;
        }
    }

    /// The next moments of everything together. The sound device asks for them again and again, and would
    /// stutter if it had to wait. So nothing here takes long or needs new memory.
    pub fn fill(&mut self, out: &mut [Frame], now: Instant) {
        out.fill([0.0; 2]);
        for clip in &mut self.clips {
            let Some(frames) = &clip.frames else {
                continue;
            };
            let late = now.saturating_duration_since(clip.began).as_secs_f64();
            let next = clip.next.get_or_insert((late * RATE as f64) as usize);
            let towards = if clip.stops { -FADE_STEP } else { FADE_STEP };
            for (sum, frame) in out.iter_mut().zip(frames.iter().skip(*next)) {
                clip.level = (clip.level + towards).clamp(0.0, 1.0);
                sum[0] += frame[0] * clip.level;
                sum[1] += frame[1] * clip.level;
            }
            *next += out.len();
            if *next >= frames.len() {
                clip.level = 0.0;
            }
        }
        for frame in out {
            let missing = self.wanted - self.gain;
            self.gain += missing.clamp(-FADE_STEP, FADE_STEP);
            *frame = frame.map(|one| limited(one * self.gain));
        }
    }
}

/// Never louder than 1. What is soft stays as it is, and only the loudest moments are pressed together.
pub(crate) fn limited(one: f32) -> f32 {
    let size = one.abs();
    if size <= SOFT_FROM {
        return one;
    }
    let room = 1.0 - SOFT_FROM;
    (SOFT_FROM + room * ((size - SOFT_FROM) / room).tanh()).copysign(one)
}

#[cfg(test)]
mod tests {
    use hobha_domain::SessionId;
    use uuid::Uuid;

    use super::*;

    /// As long as the fade, and a little more.
    const FADED: usize = (FADE * RATE as f32) as usize + 2;

    fn session() -> Of {
        Of::Scene(SessionId(Uuid::new_v4()))
    }

    fn after(began: Instant, frames: usize) -> Instant {
        began + Duration::from_secs_f64(length(frames))
    }

    /// Plays one sound that is always the same.
    fn plays(mixer: &mut Mixer, of: Of, level: f32, now: Instant) {
        let ticket = mixer.announce(of, now);
        mixer.deliver(ticket, vec![[level, -level]; RATE]);
    }

    fn next(mixer: &mut Mixer, frames: usize, now: Instant) -> Vec<Frame> {
        let mut out = vec![[9.0; 2]; frames];
        mixer.fill(&mut out, now);
        out
    }

    #[test]
    fn d9_sounds_are_added_up_and_end_by_themselves() {
        let now = Instant::now();
        let mut mixer = Mixer::default();
        assert_eq!(next(&mut mixer, 3, now), [[0.0; 2]; 3]);
        plays(&mut mixer, session(), 0.25, now);
        plays(&mut mixer, session(), 0.25, now);
        let heard = next(&mut mixer, RATE / 2, now);
        assert_eq!(heard.last(), Some(&[0.5, -0.5]));
        assert!(mixer.is_busy(after(now, RATE / 2)));
        let heard = next(&mut mixer, RATE, after(now, RATE / 2));
        assert_eq!(heard[RATE / 2 - 1], [0.5, -0.5]);
        assert_eq!(heard[RATE / 2..], vec![[0.0; 2]; RATE / 2]);
        assert!(!mixer.is_busy(after(now, RATE)));
        mixer.tidy(after(now, RATE));
        assert!(mixer.clips.is_empty());
    }

    #[test]
    fn d9_nothing_is_ever_too_loud() {
        let now = Instant::now();
        let mut mixer = Mixer::default();
        for _ in 0..12 {
            plays(&mut mixer, session(), 0.95, now);
        }
        let heard = next(&mut mixer, RATE, now);
        assert!(heard.iter().flatten().all(|one| one.abs() <= 1.0));
        // And what is not loud is not changed.
        assert_eq!([limited(0.8), limited(-0.3)], [0.8, -0.3]);
        assert!(limited(1.26) > 0.9 && limited(0.9) < 0.9);
    }

    /// The largest step from one frame to the next. A click is a large one.
    fn largest_step(heard: &[Frame]) -> f32 {
        let steps = heard.windows(2).map(|two| (two[1][0] - two[0][0]).abs());
        steps.fold(0.0, f32::max)
    }

    #[test]
    fn voi_10_silence_is_only_for_one_conversation_and_makes_no_click() {
        let now = Instant::now();
        let (mut mixer, one, other) = (Mixer::default(), session(), session());
        plays(&mut mixer, one, 0.5, now);
        plays(&mut mixer, other, 0.25, now);
        let mut heard = next(&mut mixer, 1000, now);
        mixer.silence(|of| of == one, now);
        heard.extend(next(&mut mixer, FADED, now));
        assert_eq!(heard.last(), Some(&[0.25, -0.25]));
        assert!(largest_step(&heard) < 0.002);
        mixer.silence(|_| true, now);
        assert!(!mixer.is_busy(now));
        assert_eq!(next(&mut mixer, FADED, now).last(), Some(&[0.0; 2]));
        mixer.tidy(now);
        assert!(mixer.clips.is_empty());
    }

    #[test]
    fn voi_10_a_sound_that_is_still_calculated_can_be_silenced() {
        let now = Instant::now();
        let (mut mixer, one) = (Mixer::default(), session());
        let ticket = mixer.announce(one, now);
        assert!(mixer.is_busy(now));
        mixer.silence(|of| of == one, now);
        mixer.deliver(ticket, vec![[0.5; 2]; RATE]);
        assert!(!mixer.is_busy(now));
        assert_eq!(next(&mut mixer, 100, now), [[0.0; 2]; 100]);
    }

    /// Opening the device or calculating the voice took a second. The first word is heard all the same.
    #[test]
    fn voi_02_a_voice_begins_with_its_first_word() {
        let (early, now) = (Instant::now(), after(Instant::now(), RATE));
        let mut mixer = Mixer::default();
        let ticket = mixer.announce(Of::Sample, early);
        assert!(mixer.is_busy(now)); // it waits for its frames
        let falling = (0..RATE).map(|i| [0.5 - i as f32 / RATE as f32 * 0.5; 2]);
        mixer.begin(ticket, falling.collect(), now);
        let heard = next(&mut mixer, FADED, now);
        assert!((heard.last().unwrap()[0] - 0.49).abs() < 0.01);
        assert!(mixer.is_busy(after(now, RATE / 2)));
        assert!(!mixer.is_busy(after(now, RATE)));
    }

    #[test]
    fn voi_06_volume_and_mute_change_without_a_click() {
        let now = Instant::now();
        let mut mixer = Mixer::default();
        plays(&mut mixer, session(), 0.5, now);
        let mut heard = next(&mut mixer, 1000, now);
        mixer.set_volume(50);
        heard.extend(next(&mut mixer, FADED, now));
        assert!((heard.last().unwrap()[0] - 0.125).abs() < 0.001);
        mixer.set_volume(0);
        assert!(!mixer.is_busy(now)); // nobody has to open a device for this
        heard.extend(next(&mut mixer, FADED, now));
        assert_eq!(heard.last(), Some(&[0.0, 0.0]));
        assert!(largest_step(&heard) < 0.002);
        mixer.set_volume(255);
        assert!((next(&mut mixer, FADED, now).last().unwrap()[0] - 0.5).abs() < 0.001);
    }

    #[test]
    fn rec_01_a_recording_that_has_ended_is_forgotten() {
        let now = Instant::now();
        let mut mixer = Mixer::default();
        let session = SessionId(Uuid::new_v4());
        let first = mixer.record(session, now, Duration::ZERO);
        let second = mixer.record(session, now, Duration::ZERO);
        plays(&mut mixer, Of::Speech(session), 0.5, now);
        assert_eq!(mixer.tapes.len(), 2);
        drop(first);
        plays(&mut mixer, Of::Speech(session), 0.5, now);
        assert_eq!(mixer.tapes.len(), 1);
        drop(second);
    }

    /// The device may open late, or another one may take its place.
    #[test]
    fn voi_03_a_late_device_joins_where_the_scene_is_now() {
        let now = Instant::now();
        let mut mixer = Mixer::default();
        let ticket = mixer.announce(session(), now);
        let rising = (0..RATE).map(|i| [i as f32 / RATE as f32 * 0.5; 2]);
        mixer.deliver(ticket, rising.collect());
        let heard = next(&mut mixer, FADED, after(now, RATE / 2));
        assert!((heard.last().unwrap()[0] - 0.26).abs() < 0.01);
        assert!(heard[0][0] < 0.01); // it also begins softly there

        // Lost, and open again a quarter of a second later.
        mixer.catch_up();
        let heard = next(&mut mixer, FADED, after(now, RATE * 3 / 4));
        assert!((heard.last().unwrap()[0] - 0.385).abs() < 0.01);
        // Much later, nothing of it is played any more.
        mixer.catch_up();
        assert!(!mixer.is_busy(after(now, 2 * RATE)));
        assert_eq!(next(&mut mixer, 10, after(now, 2 * RATE)), [[0.0; 2]; 10]);
    }
}
