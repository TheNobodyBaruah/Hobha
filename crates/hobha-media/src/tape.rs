//! What a recording hears of one conversation (REC-01).
//!
//! It takes the sounds before the volume and "Mute" change them, and does not need a sound device. The device and the
//! recording never wait for each other: each has its own place in the same sounds.

use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use hobha_domain::SessionId;

use crate::lock;
use crate::mixer::{FADE_STEP, Frame, Of, RATE, limited};

/// How many frames a sound needs until it is gone.
const FADE_FRAMES: i64 = (1.0 / FADE_STEP) as i64 + 1;

/// The sound of one conversation, for whoever records it. The mixer forgets it when this is dropped.
pub struct Tape(Arc<Mutex<Kept>>);

/// What the mixer has told the tape. All places are counted in frames from the beginning of the recording.
pub(crate) struct Kept {
    session: SessionId,
    started: Instant,
    /// So much later than they really were, sounds are put into the recording.
    delay: i64,
    /// Everything before this place was given away already.
    read: i64,
    sounds: Vec<Sound>,
    /// When the holding screen came and went (LIV-07), oldest first. Before the first one, everything is heard.
    turns: Vec<Turn>,
}

/// From this place on, the recording is heard, or it is silent.
#[derive(Clone, Copy)]
struct Turn {
    at: i64,
    heard: bool,
    /// How loud it was just before, from 0 to 1. A fade can be interrupted.
    before: f32,
}

/// From 0 to 1: what the holding screen leaves of the sound at this place. The newest turn counts, also if an older one lies later. Like the level of a sound, it depends only on the
/// place.
fn left(turns: &[Turn], place: i64) -> f32 {
    let Some(turn) = turns.iter().rfind(|turn| turn.at <= place) else {
        return 1.0;
    };
    let steps = (place - turn.at + 1) as f32 * FADE_STEP;
    if turn.heard {
        (turn.before + steps).min(1.0)
    } else {
        (turn.before - steps).max(0.0)
    }
}

/// A copy of this is cheap, because the frames themselves are shared and not copied.
#[derive(Clone)]
struct Sound {
    of: Of,
    frames: Arc<Vec<Frame>>,
    begins: i64,
    /// Later than `begins` if the recording began in the middle of it.
    heard_from: i64,
    stops: Option<i64>,
}

impl Sound {
    /// The place after the last frame that can be heard.
    fn ends(&self) -> i64 {
        let whole = self.begins + self.frames.len() as i64;
        self.stops
            .map_or(whole, |stops| whole.min(stops + FADE_FRAMES))
    }

    /// From 0 to 1, with the same short fades as on the device. It depends only on the place, so nobody has to
    /// remember how far a fade has come.
    fn level(&self, place: i64) -> f32 {
        let risen = |place: i64| {
            let since = (place - self.heard_from + 1) as f32;
            (since * FADE_STEP).clamp(0.0, 1.0)
        };
        match self.stops {
            Some(stops) if place >= stops => {
                let fallen = (place - stops + 1) as f32 * FADE_STEP;
                (risen(stops - 1) - fallen).max(0.0)
            }
            _ => risen(place),
        }
    }
}

fn frames_in(time: Duration) -> i64 {
    (time.as_secs_f64() * RATE as f64).round() as i64
}

impl Kept {
    /// Where a sound of this moment belongs in the recording.
    fn place(&self, at: Instant) -> i64 {
        let since = match at.checked_duration_since(self.started) {
            Some(after) => frames_in(after),
            None => -frames_in(self.started - at),
        };
        since + self.delay
    }

    /// A sound that begins, or has begun. Those of other conversations and samples of voices are not recorded.
    pub(crate) fn add(&mut self, of: Of, began: Instant, frames: &Arc<Vec<Frame>>) {
        if of != Of::Scene(self.session) && of != Of::Speech(self.session) {
            return;
        }
        let begins = self.place(began);
        self.sounds.push(Sound {
            of,
            frames: frames.clone(),
            begins,
            heard_from: begins.max(self.read),
            stops: None,
        });
    }

    pub(crate) fn silence(&mut self, which: impl Fn(Of) -> bool, now: Instant) {
        // What was given away already cannot be changed any more.
        let stops = self.place(now).max(self.read);
        for sound in &mut self.sounds {
            if which(sound.of) {
                sound.stops.get_or_insert(stops);
            }
        }
    }

    fn turn(&mut self, at: i64, heard: bool) {
        let before = left(&self.turns, at - 1);
        self.turns.push(Turn { at, heard, before });
    }
}

/// Makes a recording silent while the holding screen is on (LIV-07). Nobody who listens on this computer notices it.
pub(crate) struct Gate(ToTape);

impl Gate {
    /// Nothing more is heard, also of what was said just now and is still on its way into the recording. Says from where on
    /// it is silent, counted from the beginning of the tape.
    pub fn close(&self) -> Duration {
        let Some(kept) = self.0.upgrade() else {
            return Duration::ZERO;
        };
        let mut kept = lock(&kept);
        let at = kept.read;
        kept.turn(at, false);
        Duration::from_secs_f64((at + FADE_FRAMES) as f64 / RATE as f64)
    }

    /// What is said from `now` on is heard again.
    pub fn open(&self, now: Instant) {
        if let Some(kept) = self.0.upgrade() {
            let mut kept = lock(&kept);
            let at = kept.place(now).max(kept.read);
            kept.turn(at, true);
        }
    }
}

/// How the mixer reaches a tape. It does not keep the tape alive.
pub(crate) type ToTape = Weak<Mutex<Kept>>;

impl Tape {
    /// `started` is when the recording began. The picture of a window arrives a little late, so the sound has to wait
    /// for it: that is `delay`.
    pub(crate) fn new(session: SessionId, started: Instant, delay: Duration) -> Tape {
        Tape(Arc::new(Mutex::new(Kept {
            session,
            started,
            delay: frames_in(delay),
            read: 0,
            sounds: Vec::new(),
            turns: Vec::new(),
        })))
    }

    pub(crate) fn gate(&self) -> Gate {
        Gate(Arc::downgrade(&self.0))
    }

    pub(crate) fn kept(&self) -> &Arc<Mutex<Kept>> {
        &self.0
    }

    /// Fills `out` from its beginning with what comes next, but not with anything after `now`, and says how many
    /// frames that were. So sound and picture follow one clock, and a recorder that was held up gets
    /// everything it missed by asking again. Where nothing is heard, there is silence.
    pub fn read(&mut self, out: &mut [Frame], now: Instant) -> usize {
        // The sound device may wait for the same lock for a moment. So the frames are added up after it is free again.
        let (from, to, sounds, turns) = {
            let mut kept = lock(&self.0);
            let from = kept.read;
            let due = frames_in(now.saturating_duration_since(kept.started));
            let to = due.clamp(from, from + out.len() as i64);
            let sounds = kept.sounds.clone();
            let turns = kept.turns.clone();
            kept.read = to;
            kept.sounds.retain(|sound| sound.ends() > to);
            // The newest one before this place still says how loud it is there.
            let over = kept.turns.iter().rposition(|turn| turn.at < to);
            kept.turns.drain(..over.unwrap_or(0));
            (from, to, sounds, turns)
        };
        let out = &mut out[..(to - from) as usize];
        out.fill([0.0; 2]);
        for sound in &sounds {
            for place in sound.heard_from.max(from)..sound.ends().min(to) {
                let frame = sound.frames[(place - sound.begins) as usize];
                let sum = &mut out[(place - from) as usize];
                let level = sound.level(place);
                sum[0] += frame[0] * level;
                sum[1] += frame[1] * level;
            }
        }
        for (place, frame) in (from..).zip(&mut *out) {
            let part = left(&turns, place);
            *frame = frame.map(|one| limited(one) * part);
        }
        out.len()
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::Mixer;

    const NO_DELAY: Duration = Duration::ZERO;

    fn new_session() -> SessionId {
        SessionId(Uuid::new_v4())
    }

    fn after(began: Instant, frames: usize) -> Instant {
        began + Duration::from_secs_f64(frames as f64 / RATE as f64)
    }

    /// Everything until `now`, in blocks of this size.
    fn read(tape: &mut Tape, now: Instant, block: usize) -> Vec<Frame> {
        let (mut all, mut out) = (Vec::new(), vec![[9.0; 2]; block]);
        loop {
            let count = tape.read(&mut out, now);
            all.extend(&out[..count]);
            if count < block {
                return all;
            }
            // Without this, a fault in `read` would fill the memory of the whole computer.
            assert!(all.len() < 10 * RATE, "it never stops");
        }
    }

    /// A sound that rises from `low` to `high` in one second, so that each of its moments is another one.
    fn rising(low: f32, high: f32) -> Vec<Frame> {
        let at = |i: usize| low + (high - low) * i as f32 / RATE as f32;
        (0..RATE).map(|i| [at(i), -at(i)]).collect()
    }

    fn plays(mixer: &mut Mixer, of: Of, frames: Vec<Frame>, now: Instant) {
        let ticket = mixer.announce(of, now);
        assert!(mixer.begin(ticket, frames, now));
    }

    fn largest_step(heard: &[Frame]) -> f32 {
        let steps = heard.windows(2).map(|two| (two[1][0] - two[0][0]).abs());
        steps.fold(0.0, f32::max)
    }

    fn close(one: f32, other: f32) -> bool {
        (one - other).abs() < 0.001
    }

    /// Two sentences and a Stop in the second one. `device` does what a sound device would do meanwhile, every
    /// tenth of a second.
    fn a_conversation(
        volume: u8,
        mut device: impl FnMut(&mut Mixer, usize, Instant),
    ) -> Vec<Frame> {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        mixer.set_volume(volume);
        let mut tape = mixer.record(session, now, NO_DELAY);
        let mut heard = Vec::new();
        for tenth in 0..30 {
            let now = after(now, tenth * RATE / 10);
            match tenth {
                2 => plays(&mut mixer, Of::Speech(session), rising(0.1, 0.6), now),
                14 => plays(&mut mixer, Of::Speech(session), rising(0.5, 0.2), now),
                18 => mixer.silence(|of| of == Of::Speech(session), now),
                _ => {}
            }
            device(&mut mixer, tenth, now);
            mixer.tidy(now);
            heard.extend(read(&mut tape, now, 1600));
        }
        heard
    }

    fn device_plays(mixer: &mut Mixer, now: Instant) -> Vec<Frame> {
        let mut out = vec![[0.0; 2]; RATE / 10];
        mixer.fill(&mut out, now);
        out
    }

    #[test]
    fn rec_01_volume_mute_and_the_sound_device_do_not_change_a_recording() {
        let with_a_device = a_conversation(100, |mixer, _, now| {
            device_plays(mixer, now);
        });
        assert_eq!(with_a_device.len(), RATE * 29 / 10);
        assert!(close(with_a_device[RATE * 7 / 10][0], 0.35));
        assert!(close(with_a_device[RATE * 16 / 10][0], 0.44));
        assert_eq!(with_a_device[RATE * 13 / 10], [0.0; 2]);
        // The first sentence ends at 1.2 seconds, and as suddenly as no real one does.
        let [first, second] = [
            &with_a_device[..RATE * 11 / 10],
            &with_a_device[RATE * 13 / 10..],
        ];
        assert!(
            largest_step(first) < 0.002 && largest_step(second) < 0.002,
            "a click"
        );
        let none = a_conversation(100, |_, _, _| {});
        let muted = a_conversation(0, |mixer, _, now| {
            device_plays(mixer, now);
        });
        let muted_without_one = a_conversation(0, |_, _, _| {});
        let changing = a_conversation(100, |mixer, tenth, now| {
            mixer.set_volume([100, 0, 30][tenth % 3]);
            device_plays(mixer, now);
        });
        let headphones_pulled_out = a_conversation(100, |mixer, tenth, now| {
            if tenth % 3 == 0 {
                mixer.catch_up();
            }
            device_plays(mixer, now);
        });
        // Not `assert_eq`, which would print all the numbers.
        assert!(with_a_device == none, "without a device");
        assert!(with_a_device == muted, "muted");
        assert!(with_a_device == muted_without_one, "muted, no device");
        assert!(with_a_device == changing, "the volume changes");
        assert!(with_a_device == headphones_pulled_out, "another device");
    }

    #[test]
    fn d9_whoever_listens_does_not_notice_a_recording() {
        let played = |records: bool| {
            let (now, session) = (Instant::now(), new_session());
            let mut mixer = Mixer::default();
            let mut tape = records.then(|| mixer.record(session, now, NO_DELAY));
            plays(&mut mixer, Of::Speech(session), rising(0.1, 0.6), now);
            let mut heard = Vec::new();
            for tenth in 0..10 {
                let now = after(now, tenth * RATE / 10);
                if let Some(tape) = &mut tape {
                    read(tape, now, 700);
                }
                if tenth == 6 {
                    mixer.silence(|_| true, now);
                }
                heard.extend(device_plays(&mut mixer, now));
            }
            heard
        };
        assert!(played(false) == played(true));
    }

    #[test]
    fn rec_01_a_recorder_that_was_held_up_misses_nothing() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let mut tapes = [(); 4].map(|()| mixer.record(session, now, NO_DELAY));
        plays(
            &mut mixer,
            Of::Speech(session),
            rising(0.1, 0.6),
            after(now, 500),
        );
        plays(
            &mut mixer,
            Of::Scene(session),
            rising(0.3, 0.1),
            after(now, 900),
        );
        mixer.silence(|of| of == Of::Scene(session), after(now, 20_000));
        let end = after(now, 2 * RATE);
        let at_once = read(&mut tapes[0], end, 2 * RATE + 1);
        assert_eq!(at_once.len(), 2 * RATE);
        assert!(at_once == read(&mut tapes[1], end, 1));
        assert!(at_once == read(&mut tapes[2], end, 333));
        // By its own clock, which is never quite even.
        let mut bit_by_bit = Vec::new();
        for i in 1..=400 {
            let at = if i % 7 == 0 { i * 240 - 100 } else { i * 240 };
            bit_by_bit.extend(read(&mut tapes[3], after(now, at), 1000));
        }
        assert!(at_once == bit_by_bit);
        // It never gets anything that has not happened yet.
        assert_eq!(tapes[3].read(&mut [[0.0; 2]; 9], end), 0);
    }

    #[test]
    fn rec_01_a_recording_can_begin_in_the_middle_of_a_sentence() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        plays(&mut mixer, Of::Speech(session), rising(0.0, 0.5), now);
        let half = after(now, RATE / 2);
        let mut tape = mixer.record(session, half, NO_DELAY);
        let heard = read(&mut tape, after(half, RATE), 1600);
        assert!(heard[0][0] < 0.01, "it begins softly");
        assert!(close(heard[RATE / 4][0], 0.375));
        assert_eq!(heard[RATE / 2 + 10], [0.0; 2]);
    }

    /// The conversation may be paused, and then a private talk can be heard. Nobody else may hear that (LIV-06).
    #[test]
    fn rec_06_only_the_recorded_conversation_is_heard() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let private_talk = new_session();
        plays(&mut mixer, Of::Speech(private_talk), rising(0.5, 0.5), now);
        let mut tape = mixer.record(session, now, NO_DELAY);
        plays(&mut mixer, Of::Speech(private_talk), rising(0.5, 0.5), now);
        plays(&mut mixer, Of::Scene(private_talk), rising(0.5, 0.5), now);
        plays(&mut mixer, Of::Sample, rising(0.5, 0.5), now);
        let heard = read(&mut tape, after(now, RATE / 2), 1600);
        assert_eq!(heard.len(), RATE / 2);
        assert!(heard.iter().all(|frame| *frame == [0.0; 2]));
        // Silencing the private talk does nothing to the conversation either.
        let later = after(now, RATE / 2);
        plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), later);
        mixer.silence(|of| of == Of::Speech(private_talk), later);
        let heard = read(&mut tape, after(now, RATE), 1600);
        assert!(close(heard.last().unwrap()[0], 0.5));
    }

    #[test]
    fn rec_01_the_sound_waits_for_the_picture() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let delay = Duration::from_millis(90);
        let later = delay.as_millis() as usize * RATE / 1000;
        let mut tapes = [NO_DELAY, delay].map(|delay| mixer.record(session, now, delay));
        plays(
            &mut mixer,
            Of::Speech(session),
            rising(0.1, 0.6),
            after(now, 1000),
        );
        mixer.silence(|_| true, after(now, 30_000));
        let [at_once, delayed] = [0, 1].map(|i| read(&mut tapes[i], after(now, RATE), 1600));
        assert_eq!((at_once.len(), delayed.len()), (RATE, RATE));
        assert!(delayed[..1000 + later].iter().all(|f| *f == [0.0; 2]));
        assert!(delayed[later..] == at_once[..RATE - later]);
    }

    /// The scene of a shot is calculated after it has begun.
    #[test]
    fn rec_01_a_sound_that_comes_too_late_begins_where_it_would_be_by_then() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let mut tape = mixer.record(session, now, NO_DELAY);
        let ticket = mixer.announce(Of::Scene(session), now);
        let mut heard = read(&mut tape, after(now, RATE / 4), 1600);
        mixer.deliver(ticket, rising(0.0, 0.6));
        heard.extend(read(&mut tape, after(now, RATE), 1600));
        assert_eq!(heard[RATE / 4 - 1], [0.0; 2]);
        assert!(close(heard[RATE / 2][0], 0.3));
        assert!(largest_step(&heard) < 0.002);
    }

    /// With a delay, a Stop comes before the recorder has read that far.
    #[test]
    fn voi_10_a_stop_is_in_the_recording_at_its_moment() {
        for delay in [NO_DELAY, Duration::from_millis(90)] {
            let (now, session) = (Instant::now(), new_session());
            let mut mixer = Mixer::default();
            let mut tape = mixer.record(session, now, delay);
            plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), now);
            let stop = after(now, RATE / 2);
            let mut heard = read(&mut tape, stop, 1600);
            mixer.silence(|of| of == Of::Speech(session), stop);
            mixer.silence(|_| true, after(stop, 300)); // once is enough
            // A sentence that was silenced before it began is not in it at all.
            let ticket = mixer.announce(Of::Speech(session), stop);
            mixer.silence(|_| true, after(stop, 300));
            assert!(!mixer.begin(ticket, rising(0.5, 0.5), stop));
            heard.extend(read(&mut tape, after(now, RATE), 1600));
            let stop = RATE / 2 + frames_in(delay) as usize;
            assert!(close(heard[stop - 1][0], 0.5));
            assert_eq!(heard[stop + FADE_FRAMES as usize], [0.0; 2]);
            assert_eq!(heard.last(), Some(&[0.0; 2]));
            assert!(largest_step(&heard) < 0.002);
        }
    }

    /// The recorder may have read a little further than the moment of the Stop. Then the fade begins where it is.
    #[test]
    fn voi_10_a_stop_that_comes_too_late_makes_no_click() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let mut tape = mixer.record(session, now, NO_DELAY);
        plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), now);
        let mut heard = read(&mut tape, after(now, 10_000), 1600);
        mixer.silence(|_| true, after(now, 9_600));
        heard.extend(read(&mut tape, after(now, 20_000), 1600));
        assert!(largest_step(&heard) < 0.002);
        assert_eq!(heard[10_000 + FADE_FRAMES as usize], [0.0; 2]);
    }

    /// The user hears everything. The video has silence from the click on, also for what is still on its way into it.
    #[test]
    fn liv_07_the_holding_screen_silences_only_the_recording() {
        for delay in [NO_DELAY, Duration::from_millis(90)] {
            let (now, session) = (Instant::now(), new_session());
            let mut mixer = Mixer::default();
            let mut tape = mixer.record(session, now, delay);
            let gate = tape.gate();
            plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), now);
            let mut heard = read(&mut tape, after(now, RATE / 2), 1600);
            gate.close();
            gate.close(); // twice is the same as once
            // This one begins while it is silent, and is still heard when that ends.
            let second = after(now, RATE);
            heard.extend(read(&mut tape, second, 1600));
            plays(&mut mixer, Of::Speech(session), rising(0.4, 0.4), second);
            heard.extend(read(&mut tape, after(now, RATE * 3 / 2), 1600));
            gate.open(after(now, RATE * 3 / 2));
            gate.open(after(now, RATE * 3 / 2 + 500));
            heard.extend(read(&mut tape, after(now, RATE * 2), 1600));

            let later = frames_in(delay) as usize;
            assert!(close(heard[RATE / 2 - 1][0], 0.5));
            let silent = RATE / 2 + FADE_FRAMES as usize..RATE * 3 / 2 + later;
            assert!(heard[silent].iter().all(|frame| *frame == [0.0; 2]));
            assert!(close(heard[RATE * 7 / 4 + later][0], 0.4));
            assert!(largest_step(&heard) < 0.002, "a click");
            // Whoever listens heard the second sentence all the time.
            let listens = device_plays(&mut mixer, after(second, RATE / 4));
            assert!(close(listens.last().unwrap()[0], 0.4));
        }
    }

    #[test]
    fn liv_07_the_silence_does_not_depend_on_how_much_is_read_at_once() {
        let heard = |block: usize| {
            let (now, session) = (Instant::now(), new_session());
            let mut mixer = Mixer::default();
            let mut tape = mixer.record(session, now, Duration::from_millis(90));
            let gate = tape.gate();
            plays(&mut mixer, Of::Speech(session), rising(0.2, 0.7), now);
            let mut heard = read(&mut tape, after(now, 20_000), block);
            gate.close();
            // Back again in the middle of the fade, which takes 720 frames, and then away once more.
            heard.extend(read(&mut tape, after(now, 20_300), block));
            gate.open(after(
                now,
                20_300 - frames_in(Duration::from_millis(90)) as usize,
            ));
            heard.extend(read(&mut tape, after(now, 20_500), block));
            gate.close();
            heard.extend(read(&mut tape, after(now, 40_000), block));
            heard
        };
        let at_once = heard(50_000);
        assert!(largest_step(&at_once) < 0.002, "a click");
        assert!(at_once == heard(1) && at_once == heard(333));
        assert_eq!(at_once[21_500], [0.0; 2]);
    }

    /// The sound waits for the picture, so it comes back a little later. The user can want the holding screen again before.
    #[test]
    fn liv_07_a_second_click_counts_before_the_sound_is_back() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let mut tape = mixer.record(session, now, Duration::from_millis(90));
        let gate = tape.gate();
        gate.close();
        read(&mut tape, after(now, 10_000), 1600);
        plays(
            &mut mixer,
            Of::Speech(session),
            rising(0.5, 0.5),
            after(now, 10_000),
        );
        gate.open(after(now, 10_000));
        gate.close();
        let heard = read(&mut tape, after(now, RATE), 1600);
        assert!(heard.iter().all(|frame| *frame == [0.0; 2]));
    }

    #[test]
    fn rec_01_nothing_is_too_loud_and_what_is_over_is_forgotten() {
        let (now, session) = (Instant::now(), new_session());
        let mut mixer = Mixer::default();
        let mut tape = mixer.record(session, now, NO_DELAY);
        for _ in 0..12 {
            plays(&mut mixer, Of::Speech(session), rising(0.9, 0.9), now);
        }
        let heard = read(&mut tape, after(now, RATE / 2), 1600);
        assert!(heard.iter().flatten().all(|one| one.abs() <= 1.0));
        assert_eq!(lock(tape.kept()).sounds.len(), 12);
        read(&mut tape, after(now, RATE), 1600);
        assert!(lock(tape.kept()).sounds.is_empty());
        // Two hours of silence are silence, and nothing goes wrong with the numbers.
        let evening = after(now, 7200 * RATE);
        lock(tape.kept()).read = 7200 * RATE as i64 - 500;
        plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), evening);
        let heard = read(&mut tape, after(evening, RATE / 2), 1600);
        assert_eq!(heard[499], [0.0; 2]);
        assert!(close(heard[500 + RATE / 4][0], 0.5));
        // The end of a recording.
        let left = Arc::downgrade(tape.kept());
        drop(tape);
        plays(&mut mixer, Of::Speech(session), rising(0.5, 0.5), evening);
        assert!(left.upgrade().is_none());
    }
}
