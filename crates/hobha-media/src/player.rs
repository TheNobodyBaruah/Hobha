//! Plays the sound of the mixer on this computer.
//!
//! A thread of its own opens and closes the device, because that can take long. So nobody who fires, writes or
//! presses Stop ever waits for a sound driver.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hobha_domain::SessionId;

use crate::device::UsualDevice;
use crate::mixer::{Mixer, Of};
use crate::{Loudness, Scene, Side, Speakers, Spoken, Tape, effects, lock, speech};

/// How often the thread looks at the device while it is open.
const LOOK: Duration = Duration::from_millis(100);
/// An open device can keep the computer from sleeping, so it is closed after this long without a sound.
const QUIET: Duration = Duration::from_secs(5);
/// The first wait after a device could not be opened. Each wait is twice as long as the one before.
const TRY_AGAIN: Duration = Duration::from_millis(200);
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Where the sound goes. Tests have a pretend one.
pub(crate) trait Output: Send {
    fn open(&mut self, mixer: Arc<Mutex<Mixer>>) -> Result<Box<dyn Opened>, String>;
}

/// It plays until it is dropped.
pub(crate) trait Opened: Send {
    /// Somebody unplugged it, or the system took it away.
    fn is_lost(&self) -> bool;
}

/// Something for the thread to do.
enum Order {
    /// Calculate this scene, and see to it that it is heard.
    Play { ticket: u64, scene: Scene },
    /// Begin with this voice as soon as it can be heard, and then tell whoever waits for it.
    Say {
        ticket: u64,
        sound: Vec<f32>,
        from: Side,
        begins: Box<dyn FnOnce() + Send>,
    },
    /// Something has changed in the mixer.
    Look,
}

/// The speakers of this computer. The device is only open while something is heard.
pub struct Player {
    mixer: Arc<Mutex<Mixer>>,
    effects: Mutex<bool>,
    /// The thread ends when this is dropped.
    orders: Sender<Order>,
}

impl Default for Player {
    fn default() -> Player {
        Player::on(Box::new(UsualDevice))
    }
}

impl Player {
    pub(crate) fn on(output: Box<dyn Output>) -> Player {
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let (orders, inbox) = channel();
        let thread = Thread {
            mixer: mixer.clone(),
            output,
            device: None,
            heard_at: Instant::now(),
            failed: None,
        };
        // Without this thread there is no sound, and everything else works.
        let started = thread::Builder::new().name("sound".into());
        if let Err(error) = started.spawn(move || thread.work(&inbox)) {
            eprintln!("There will be no sound: {error}");
        }
        Player {
            mixer,
            effects: Mutex::new(true),
            orders,
        }
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order); // it fails without the thread, and then there is no sound
    }
}

impl Speakers for Player {
    fn play(&self, scene: Scene) {
        if *lock(&self.effects) {
            // Announced here, so that a Stop that comes next already finds it.
            let ticket = lock(&self.mixer).announce(Of::Scene(scene.session), Instant::now());
            self.order(Order::Play { ticket, scene });
        }
    }

    fn try_voice(&self, sound: Vec<f32>) {
        let mut mixer = lock(&self.mixer);
        mixer.silence(|of| of == Of::Sample, Instant::now());
        let ticket = mixer.announce(Of::Sample, Instant::now());
        drop(mixer);
        self.order(Order::Say {
            ticket,
            sound,
            from: Side(0.0),
            begins: Box::new(|| {}),
        });
    }

    fn say(&self, spoken: Spoken, begins: Box<dyn FnOnce() + Send>) {
        let of = Of::Speech(spoken.session);
        let ticket = {
            let mut mixer = lock(&self.mixer);
            // Two voices are never heard at once.
            mixer.silence(|other| other == Of::Sample, Instant::now());
            mixer.announce(of, Instant::now())
        };
        self.order(Order::Say {
            ticket,
            sound: spoken.sound,
            from: spoken.from,
            begins,
        });
    }

    fn silence(&self, session: SessionId) {
        let own = [Of::Scene(session), Of::Speech(session)];
        lock(&self.mixer).silence(|of| own.contains(&of), Instant::now());
    }

    fn set(&self, loudness: Loudness) {
        *lock(&self.effects) = loudness.effects;
        let mut mixer = lock(&self.mixer);
        mixer.set_volume(if loudness.muted { 0 } else { loudness.volume });
        if !loudness.effects {
            mixer.silence(|of| matches!(of, Of::Scene(_)), Instant::now());
        }
        drop(mixer);
        self.order(Order::Look);
    }

    fn record(&self, session: SessionId, started: Instant, delay: Duration) -> Tape {
        lock(&self.mixer).record(session, started, delay)
    }
}

struct Thread {
    mixer: Arc<Mutex<Mixer>>,
    output: Box<dyn Output>,
    device: Option<Box<dyn Opened>>,
    /// When something was heard last.
    heard_at: Instant,
    failed: Option<Failed>,
}

/// The device could not be opened.
struct Failed {
    again_at: Instant,
    wait: Duration,
}

impl Thread {
    fn work(mut self, inbox: &Receiver<Order>) {
        loop {
            // While nothing plays and nothing is open, it sleeps until somebody wants something.
            let sleeps = self.device.is_none() && !lock(&self.mixer).is_busy(Instant::now());
            let order = if sleeps {
                inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                inbox.recv_timeout(LOOK)
            };
            match order {
                Ok(Order::Play { ticket, scene }) => {
                    let frames = effects::scene(scene.shooter, scene.from, scene.to);
                    lock(&self.mixer).deliver(ticket, frames);
                }
                Ok(Order::Say {
                    ticket,
                    sound,
                    from,
                    begins,
                }) => {
                    let frames = speech::from_side(&sound, from);
                    // First the device, because opening it takes a moment. The voice must not begin before it.
                    if self.device.is_none() && lock(&self.mixer).can_be_heard() {
                        self.open(Instant::now());
                    }
                    if lock(&self.mixer).begin(ticket, frames, Instant::now()) {
                        begins();
                    }
                }
                Ok(Order::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.look_after_the_device();
        }
    }

    fn look_after_the_device(&mut self) {
        let now = Instant::now();
        if self.device.as_ref().is_some_and(|device| device.is_lost()) {
            self.device = None;
        }
        let is_busy = {
            let mut mixer = lock(&self.mixer);
            mixer.tidy(now);
            mixer.is_busy(now)
        };
        if is_busy {
            self.heard_at = now;
            if self.device.is_none() {
                self.open(now);
            }
        } else if now.duration_since(self.heard_at) >= QUIET {
            self.device = None;
        }
    }

    fn open(&mut self, now: Instant) {
        if self.failed.as_ref().is_some_and(|last| now < last.again_at) {
            return;
        }
        lock(&self.mixer).catch_up();
        match self.output.open(self.mixer.clone()) {
            Ok(device) => {
                self.device = Some(device);
                self.failed = None;
            }
            Err(why) => {
                // Once for each time that it fails, and not once for each try.
                let wait = match &self.failed {
                    Some(last) => (last.wait * 2).min(LONGEST_WAIT),
                    None => {
                        eprintln!("Hobha cannot play sound now: {why}");
                        TRY_AGAIN
                    }
                };
                self.failed = Some(Failed {
                    again_at: now + wait,
                    wait,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use hobha_domain::Avatar;
    use uuid::Uuid;

    use super::*;
    use crate::{RATE, Shooter};

    /// A device without sound. It can be missing, and it can be lost.
    #[derive(Clone, Default)]
    struct Pretend {
        missing: Arc<AtomicBool>,
        lost: Arc<AtomicBool>,
        opened: Arc<AtomicUsize>,
        is_open: Arc<AtomicBool>,
        /// It takes a moment to open it.
        is_slow: Arc<AtomicBool>,
    }

    struct PretendOpened(Pretend);

    impl Output for Pretend {
        fn open(&mut self, _: Arc<Mutex<Mixer>>) -> Result<Box<dyn Opened>, String> {
            if self.missing.load(Ordering::SeqCst) {
                return Err("there is none".into());
            }
            if self.is_slow.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(700));
            }
            self.lost.store(false, Ordering::SeqCst);
            self.is_open.store(true, Ordering::SeqCst);
            self.opened.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(PretendOpened(self.clone())))
        }
    }

    impl Opened for PretendOpened {
        fn is_lost(&self) -> bool {
            self.0.lost.load(Ordering::SeqCst)
        }
    }

    impl Drop for PretendOpened {
        fn drop(&mut self) {
            self.0.is_open.store(false, Ordering::SeqCst);
        }
    }

    fn a_shot(session: SessionId) -> Scene {
        Scene {
            session,
            shooter: Shooter::Agent(Avatar::Voltkit),
            from: Side(-0.5),
            to: Side(0.5),
        }
    }

    fn new_session() -> SessionId {
        SessionId(Uuid::new_v4())
    }

    /// Waits until this is so, for at most five seconds.
    fn wait_for(what: &str, is_so: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !is_so() {
            assert!(Instant::now() < end, "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// The loudest moment of what is left of the scene. A slow computer may be far into it already.
    fn heard(player: &Player) -> f32 {
        let mut out = vec![[0.0; 2]; 4 * RATE];
        let mut mixer = lock(&player.mixer);
        mixer.catch_up();
        mixer.fill(&mut out, Instant::now());
        out.iter().flatten().fold(0.0, |most, one| most.max(*one))
    }

    #[test]
    fn voi_06_the_device_is_open_only_while_something_is_heard() {
        let device = Pretend::default();
        let player = Player::on(Box::new(device.clone()));
        thread::sleep(LOOK * 2);
        assert_eq!(device.opened.load(Ordering::SeqCst), 0);
        player.play(a_shot(new_session()));
        wait_for("it opens", || device.is_open.load(Ordering::SeqCst));
        wait_for("it is heard", || heard(&player) > 0.05);
        drop(player);
        wait_for("it closes with Hobha", || {
            !device.is_open.load(Ordering::SeqCst)
        });
    }

    #[test]
    fn voi_10_silence_is_for_one_conversation() {
        let player = Player::on(Box::new(Pretend::default()));
        let (one, other) = (new_session(), new_session());
        player.play(a_shot(one));
        wait_for("it is heard", || heard(&player) > 0.05);
        player.silence(other);
        assert!(heard(&player) > 0.05);
        player.silence(one);
        assert_eq!(heard(&player), 0.0);
    }

    /// Stop can come while the sound is still being calculated.
    #[test]
    fn voi_10_nothing_is_heard_after_a_stop_that_comes_at_once() {
        let player = Player::on(Box::new(Pretend::default()));
        let one = new_session();
        player.play(a_shot(one));
        player.silence(one);
        // The next sound is calculated after the one that was silenced, so by then both are there.
        let other = new_session();
        player.play(a_shot(other));
        wait_for("the other one is heard", || heard(&player) > 0.05);
        player.silence(other);
        assert_eq!(heard(&player), 0.0);
    }

    #[test]
    fn voi_13_without_effects_and_when_muted_no_device_is_opened() {
        let device = Pretend::default();
        let player = Player::on(Box::new(device.clone()));
        let loudness = Loudness {
            volume: 80,
            muted: false,
            effects: false,
        };
        player.set(loudness);
        player.play(a_shot(new_session()));
        assert!(!lock(&player.mixer).is_busy(Instant::now()));
        let muted = Loudness {
            effects: true,
            muted: true,
            ..loudness
        };
        player.set(muted);
        player.play(a_shot(new_session()));
        thread::sleep(LOOK * 3);
        assert_eq!(device.opened.load(Ordering::SeqCst), 0);
        // The scene goes on meanwhile, so the rest of it is heard.
        player.set(Loudness {
            muted: false,
            ..muted
        });
        wait_for("it opens", || device.is_open.load(Ordering::SeqCst));
        wait_for("it is heard", || heard(&player) > 0.05);
        // Switching them off counts at once.
        player.set(loudness);
        assert_eq!(heard(&player), 0.0);
    }

    /// Half a second of a voice, on a device that needs longer than that to open.
    #[test]
    fn voi_02_a_voice_waits_until_the_device_is_open() {
        let device = Pretend::default();
        device.is_slow.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device.clone()));
        player.try_voice(vec![0.5; crate::VOICE_RATE / 2]);
        wait_for("it is heard", || heard(&player) > 0.4);
        assert!(device.is_open.load(Ordering::SeqCst));
        wait_for("it is over", || {
            !lock(&player.mixer).is_busy(Instant::now())
        });
    }

    #[test]
    fn voi_13_a_voice_does_not_depend_on_the_effects() {
        let player = Player::on(Box::new(Pretend::default()));
        let loudness = Loudness {
            volume: 100,
            muted: false,
            effects: false,
        };
        player.set(loudness);
        player.try_voice(vec![0.5; crate::VOICE_RATE * 20]);
        wait_for("it is heard", || heard(&player) > 0.4);
        player.set(loudness);
        player.silence(new_session());
        assert!(heard(&player) > 0.4);
        // The next one takes its place, so there are never two at once.
        player.try_voice(vec![0.1; crate::VOICE_RATE * 20]);
        wait_for("only the next one is heard", || {
            let now = heard(&player);
            now > 0.05 && now < 0.15
        });
        player.set(Loudness {
            muted: true,
            ..loudness
        });
        wait_for("mute counts for it too", || heard(&player) == 0.0);
    }

    fn says(player: &Player, session: SessionId, level: f32) -> Receiver<()> {
        let (tell, told) = channel();
        let spoken = Spoken {
            session,
            from: Side(0.0),
            sound: vec![level; crate::VOICE_RATE * 20],
        };
        let begins = move || {
            let _ = tell.send(());
        };
        player.say(spoken, Box::new(begins));
        told
    }

    const LONG: Duration = Duration::from_secs(5);

    #[test]
    fn voi_08_a_speech_says_when_it_begins_and_effects_do_not_matter() {
        let device = Pretend::default();
        device.is_slow.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device.clone()));
        let session = new_session();
        let began = says(&player, session, 0.5);
        assert!(began.try_recv().is_err(), "the device is not open yet");
        began.recv_timeout(LONG).unwrap();
        assert!(device.is_open.load(Ordering::SeqCst));
        assert!(heard(&player) > 0.4);
        player.set(Loudness {
            volume: 100,
            muted: false,
            effects: false,
        });
        assert!(heard(&player) > 0.4);
        player.silence(new_session());
        assert!(heard(&player) > 0.4);
        player.silence(session);
        assert_eq!(heard(&player), 0.0);
    }

    /// Whoever waits for it is told so, because the end of the wait is dropped.
    #[test]
    fn voi_10_a_speech_that_was_silenced_never_begins() {
        let device = Pretend::default();
        device.is_slow.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device));
        let session = new_session();
        let began = says(&player, session, 0.5);
        player.silence(session);
        assert_eq!(
            began.recv_timeout(LONG),
            Err(RecvTimeoutError::Disconnected)
        );
        assert_eq!(heard(&player), 0.0);
    }

    /// The conversation keeps its pace, and can be heard again at any moment (VOI-06).
    #[test]
    fn voi_07_without_sound_a_speech_begins_as_well() {
        let device = Pretend::default();
        device.missing.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device.clone()));
        says(&player, new_session(), 0.5)
            .recv_timeout(LONG)
            .unwrap();
        let muted = Loudness {
            volume: 100,
            muted: true,
            effects: true,
        };
        player.set(muted);
        says(&player, new_session(), 0.5)
            .recv_timeout(LONG)
            .unwrap();
        assert_eq!(device.opened.load(Ordering::SeqCst), 0);
        device.missing.store(false, Ordering::SeqCst);
        player.set(Loudness {
            muted: false,
            ..muted
        });
        wait_for("it is heard again", || heard(&player) > 0.4);
    }

    /// A recording has the voice at its normal loudness, whatever the user hears of it, and also what comes after it.
    #[test]
    fn rec_01_a_muted_conversation_without_a_device_is_recorded() {
        let device = Pretend::default();
        device.missing.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device.clone()));
        let muted = Loudness {
            volume: 30,
            muted: true,
            effects: true,
        };
        player.set(muted);
        let (session, started) = (new_session(), Instant::now());
        let mut tape = player.record(session, started, Duration::from_millis(90));
        says(&player, session, 0.5).recv_timeout(LONG).unwrap();
        let mut out = vec![[0.0; 2]; RATE / 100];
        let mut loudest = |player: &Player| {
            let mut last = 0.0;
            let now = Instant::now();
            for _ in 0..10_000 {
                let count = tape.read(&mut out, now);
                last = out[..count].last().map_or(last, |frame| frame[0]);
                if count < out.len() {
                    assert!(!lock(&player.mixer).can_be_heard());
                    return last;
                }
            }
            panic!("it never stops");
        };
        let mut wait_for_level = |level: f32| {
            let end = Instant::now() + LONG;
            while (loudest(&player) - level).abs() > 0.01 {
                assert!(Instant::now() < end, "never {level}");
                thread::sleep(Duration::from_millis(5));
            }
        };
        wait_for_level(0.5);
        player.silence(session);
        wait_for_level(0.0);
        // The scene of a shot is in it too.
        player.play(a_shot(session));
        let end = Instant::now() + LONG;
        while loudest(&player).abs() < 0.02 {
            assert!(Instant::now() < end, "the shot is not heard");
        }
        assert_eq!(device.opened.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn voi_07_without_a_device_everything_goes_on_and_it_is_tried_again() {
        let device = Pretend::default();
        device.missing.store(true, Ordering::SeqCst);
        let player = Player::on(Box::new(device.clone()));
        player.play(a_shot(new_session()));
        thread::sleep(LOOK * 2);
        assert_eq!(device.opened.load(Ordering::SeqCst), 0);
        device.missing.store(false, Ordering::SeqCst);
        wait_for("it is there now", || device.is_open.load(Ordering::SeqCst));
        // Somebody pulls out the headphones.
        device.lost.store(true, Ordering::SeqCst);
        wait_for("it opens the next one", || {
            device.opened.load(Ordering::SeqCst) == 2
        });
        assert!(heard(&player) > 0.05);
    }
}
