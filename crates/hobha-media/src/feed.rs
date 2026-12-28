//! Brings the sound of the mixer into the form that a device wants.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use cpal::{FromSample, Sample};

use crate::mixer::{Frame, Mixer, RATE};

/// How many frames are taken from the mixer at once, about 5 milliseconds.
const TOGETHER: usize = 256;

pub struct Feed {
    mixer: Arc<Mutex<Mixer>>,
    /// How many frames of the mixer pass for one of the device.
    step: f64,
    /// Where the device is between the last frame and the next one, from 0 to 1.
    between: f64,
    last: Frame,
    next: Frame,
    ready: [Frame; TOGETHER],
    used: usize,
}

impl Feed {
    /// `rate` is how many frames the device plays in one second.
    pub fn new(mixer: Arc<Mutex<Mixer>>, rate: u32) -> Feed {
        Feed {
            mixer,
            step: RATE as f64 / f64::from(rate),
            between: 1.0,
            last: [0.0; 2],
            next: [0.0; 2],
            ready: [[0.0; 2]; TOGETHER],
            used: TOGETHER,
        }
    }

    /// Fills what the device plays next. It has one number for each of its channels, again and again.
    pub fn fill<T: Sample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        for places in out.chunks_mut(channels.max(1)) {
            while self.between >= 1.0 {
                self.last = self.next;
                self.next = self.take();
                self.between -= 1.0;
            }
            let part = self.between as f32;
            let [left, right] = [0, 1].map(|i| self.last[i] + (self.next[i] - self.last[i]) * part);
            self.between += self.step;
            match places {
                [both] => *both = T::from_sample((left + right) / 2.0),
                [first, second, others @ ..] => {
                    *first = T::from_sample(left);
                    *second = T::from_sample(right);
                    others.fill(T::EQUILIBRIUM); // silence
                }
                [] => {}
            }
        }
    }

    fn take(&mut self) -> Frame {
        if self.used == TOGETHER {
            // Whoever else has the mixer only changes a few numbers in it, so this wait is very short.
            let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
            mixer.fill(&mut self.ready, Instant::now());
            self.used = 0;
        }
        self.used += 1;
        self.ready[self.used - 1]
    }
}

#[cfg(test)]
mod tests {
    use hobha_domain::SessionId;
    use uuid::Uuid;

    use super::*;

    /// A tone of 480 swings in a second, left only.
    fn tone(rate: u32, channels: usize) -> Vec<f32> {
        let (mut mixer, session) = (Mixer::default(), SessionId(Uuid::new_v4()));
        let ticket = mixer.announce(session, Instant::now());
        let swing = |i: usize| (i as f32 * 480.0 / RATE as f32 * std::f32::consts::TAU).sin() * 0.5;
        mixer.deliver(ticket, (0..RATE).map(|i| [swing(i), 0.0]).collect());
        let mut out = vec![0.0; rate as usize / 2 * channels];
        Feed::new(Arc::new(Mutex::new(mixer)), rate).fill(&mut out, channels);
        out
    }

    fn swings(heard: &[f32]) -> usize {
        let rises = |two: &&[f32]| two[0] < 0.0 && two[1] >= 0.0;
        heard.windows(2).filter(rises).count()
    }

    #[test]
    fn d9_a_tone_stays_the_same_on_every_device() {
        for rate in [44_100, 48_000, 96_000, 192_000, 16_000] {
            let heard: Vec<f32> = tone(rate, 2).iter().step_by(2).copied().collect();
            assert!((238..=241).contains(&swings(&heard)), "{rate}");
        }
    }

    #[test]
    fn d9_devices_with_one_or_many_channels() {
        let loudest = |heard: &[f32], channel, channels| {
            let one = heard.iter().skip(channel).step_by(channels);
            one.fold(0.0_f32, |most, one| most.max(one.abs()))
        };
        assert!((loudest(&tone(48_000, 1), 0, 1) - 0.25).abs() < 0.01);
        let six = tone(48_000, 6);
        assert!((loudest(&six, 0, 6) - 0.5).abs() < 0.01);
        assert!((1..6).all(|channel| loudest(&six, channel, 6) == 0.0));
        // Whole numbers have their silence in another place.
        let mut whole = [9_u16; 4];
        Feed::new(Arc::default(), 48_000).fill(&mut whole, 2);
        assert_eq!(whole, [32_768; 4]);
    }
}
