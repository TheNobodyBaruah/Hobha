//! Brings a voice into the form of the mixer. Voices have half as many moments in a second.

use std::f32::consts::PI;

use crate::effects::{Side, ears};
use crate::mixer::{Frame, RATE};

/// How many moments of a voice make one second.
pub const VOICE_RATE: usize = RATE / 2;

/// How many neighbours on each side decide what lies between two moments. With only one on each side, an "s" would get
/// a second, false tone above it.
const NEIGHBOURS: usize = 16;

/// As loud from this side as [`in_the_middle`] (VOI-05).
#[must_use]
pub fn from_side(sound: &[f32], side: Side) -> Vec<Frame> {
    // In the middle, each ear gets only a part of 1. There a voice is not made softer.
    let [middle, _] = ears(Side(0.0));
    let [left, right] = ears(side).map(|part| part / middle);
    let mut frames = in_the_middle(sound);
    for frame in &mut frames {
        *frame = [frame[0] * left, frame[1] * right];
    }
    frames
}

/// The same sound for both ears.
#[must_use]
pub fn in_the_middle(sound: &[f32]) -> Vec<Frame> {
    let weights = weights();
    let mut frames = Vec::with_capacity(sound.len() * 2);
    for (place, one) in sound.iter().enumerate() {
        let between: f32 = (0..NEIGHBOURS)
            .map(|far| {
                let before = place.checked_sub(far).map_or(0.0, |place| sound[place]);
                let after = sound.get(place + 1 + far).unwrap_or(&0.0);
                weights[far] * (before + after)
            })
            .sum();
        frames.extend([[*one; 2], [between; 2]]);
    }
    frames
}

/// The weights of the curve that goes through all moments and has no tone that was not there ("sinc"), with soft ends.
fn weights() -> [f32; NEIGHBOURS] {
    let weights: [f32; NEIGHBOURS] = std::array::from_fn(|far| {
        let away = far as f32 + 0.5;
        let soft_end = (PI * away / (2 * NEIGHBOURS) as f32).cos().powi(2);
        (PI * away).sin() / (PI * away) * soft_end
    });
    // A sound that stays the same has to stay the same.
    let all: f32 = weights.iter().sum::<f32>() * 2.0;
    weights.map(|one| one / all)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    /// How much of this tone is in the sound, from 0 to 1.
    fn tone_in(heard: &[Frame], hertz: f32) -> f32 {
        // Without the ends, where neighbours are missing.
        let inner = &heard[RATE / 10..RATE * 9 / 10];
        let (mut a, mut b) = (0.0, 0.0);
        for (i, [left, _]) in inner.iter().enumerate() {
            let turn = (i as f32 * hertz / RATE as f32).fract() * TAU;
            a += left * turn.cos();
            b += left * turn.sin();
        }
        2.0 * a.hypot(b) / inner.len() as f32
    }

    #[test]
    fn voi_05_a_voice_comes_a_little_from_its_side() {
        let power = |side: f32| {
            let frames = from_side(&[0.5; 1000], Side(side));
            let [left, right] = frames[1000];
            (left, right, left * left + right * right)
        };
        let (left, right, all) = power(-0.8);
        assert!(left > right * 1.5, "{left} {right}");
        assert!(right > 0.1, "never in one ear only");
        let (left, right, middle) = power(0.0);
        assert!((left - 0.5).abs() < 0.001 && (right - 0.5).abs() < 0.001);
        assert!((all - middle).abs() < 0.001);
        assert!(power(0.8).1 > power(0.8).0 * 1.5);
    }

    #[test]
    fn voi_02_a_voice_keeps_its_tones_and_gets_no_others() {
        for hertz in [200.0, 1000.0, 6000.0, 9000.0] {
            let wave = |i| (i as f32 * hertz / VOICE_RATE as f32 * TAU).sin();
            let sound: Vec<f32> = (0..VOICE_RATE).map(wave).collect();
            let heard = in_the_middle(&sound);
            assert_eq!(heard.len(), RATE);
            assert!((tone_in(&heard, hertz) - 1.0).abs() < 0.02, "{hertz}");
            // The false tone lies as far below the end of what a voice can have as this one lies above zero.
            let falsely = tone_in(&heard, VOICE_RATE as f32 - hertz);
            assert!(falsely < 0.01, "{hertz}: {falsely}");
        }
        assert!(in_the_middle(&[]).is_empty());
    }
}
