//! How loud a sound is for our ears, as broadcasters measure it (ITU BS.1770). Two filters first make high sounds stronger
//! and very deep ones weaker, because that is how we hear.

use std::f64::consts::PI;

use crate::RATE;

/// How loud every voice is in the end, in LUFS. Louder, the highest peaks would be cut.
pub(crate) const LOUDNESS: f32 = -22.0;
/// Nothing is made louder than this many times. Otherwise a sound that is almost silent would become noise.
const MOST: f32 = 8.0;

/// It is measured in parts of 0.4 seconds, and a new one begins every 0.1 seconds.
const PART: usize = RATE * 2 / 5;
const STEP: usize = RATE / 10;

/// Makes one sentence as loud as all other voices (VOI-01).
pub(crate) fn level(sound: &mut [f32]) {
    let Some(measured) = measure(sound) else {
        return; // there is nothing to hear
    };
    let gain = 10_f32.powf((LOUDNESS - measured) / 20.0).min(MOST);
    for one in sound {
        *one *= gain;
    }
}

/// In LUFS. `None` if it is silent.
fn measure(sound: &[f32]) -> Option<f32> {
    let mut filters = [Filter::high(), Filter::deep()];
    let filtered: Vec<f64> = sound
        .iter()
        .map(|one| {
            filters
                .iter_mut()
                .fold(f64::from(*one), |one, filter| filter.next(one))
        })
        .collect();
    let power = |part: &[f64]| part.iter().map(|one| one * one).sum::<f64>() / part.len() as f64;
    let powers: Vec<f64> = if filtered.len() < PART {
        vec![power(&filtered)]
    } else {
        filtered.windows(PART).step_by(STEP).map(power).collect()
    };
    // The pauses between words do not count. First what is almost silent is left out, then what is much softer than the rest.
    let heard = louder_than(&powers, -70.0);
    let average = in_lufs(average(&heard)?);
    let heard = louder_than(&heard, average - 10.0);
    Some(in_lufs(self::average(&heard)?) as f32)
}

fn in_lufs(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

fn louder_than(powers: &[f64], least: f64) -> Vec<f64> {
    let powers = powers.iter().copied();
    powers.filter(|power| in_lufs(*power) > least).collect()
}

fn average(powers: &[f64]) -> Option<f64> {
    (!powers.is_empty()).then(|| powers.iter().sum::<f64>() / powers.len() as f64)
}

/// Each new number is made from the last three that came in, and the last two that went out.
struct Filter {
    from_in: [f64; 3],
    from_out: [f64; 2],
    last_in: [f64; 2],
    last_out: [f64; 2],
}

impl Filter {
    // The standard lists the numbers of both filters only for 48,000 moments a second. These formulas give the same ones,
    // and also those for our 24,000.

    fn high() -> Filter {
        let (at, width) = (turn(1681.974450955533), 0.7071752369554196);
        let up = 10_f64.powf(3.999843853973347 / 20.0);
        let middle = up.powf(0.4996667741545416);
        let whole = 1.0 + at / width + at * at;
        Filter::new(
            [
                (up + middle * at / width + at * at) / whole,
                2.0 * (at * at - up) / whole,
                (up - middle * at / width + at * at) / whole,
            ],
            at,
            width,
        )
    }

    fn deep() -> Filter {
        Filter::new(
            [1.0, -2.0, 1.0],
            turn(38.13547087602444),
            0.5003270373238773,
        )
    }

    fn new(from_in: [f64; 3], at: f64, width: f64) -> Filter {
        let whole = 1.0 + at / width + at * at;
        Filter {
            from_in,
            from_out: [
                2.0 * (at * at - 1.0) / whole,
                (1.0 - at / width + at * at) / whole,
            ],
            last_in: [0.0; 2],
            last_out: [0.0; 2],
        }
    }

    fn next(&mut self, one: f64) -> f64 {
        let out = self.from_in[0] * one
            + self.from_in[1] * self.last_in[0]
            + self.from_in[2] * self.last_in[1]
            - self.from_out[0] * self.last_out[0]
            - self.from_out[1] * self.last_out[1];
        self.last_in = [one, self.last_in[0]];
        self.last_out = [out, self.last_out[0]];
        out
    }
}

fn turn(times_a_second: f64) -> f64 {
    (PI * times_a_second / RATE as f64).tan()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(times_a_second: f32, high: f32, seconds: f32) -> Vec<f32> {
        let step = times_a_second * std::f32::consts::TAU / RATE as f32;
        let moments = (seconds * RATE as f32) as usize;
        (0..moments)
            .map(|n| (n as f32 * step).sin() * high)
            .collect()
    }

    /// The standard itself gives this example.
    #[test]
    fn voi_01_the_meter_measures_as_the_standard_says() {
        let near = |sound: &[f32], wanted: f32| {
            let measured = measure(sound).unwrap();
            assert!((measured - wanted).abs() < 0.1, "{measured}, not {wanted}");
        };
        near(&tone(997.0, 1.0, 2.0), -3.01);
        near(&tone(997.0, 0.1, 2.0), -23.01);
        near(&tone(997.0, 0.1, 0.2), -23.01); // one short word
        // A pause between two words changes nothing.
        let paused = [
            tone(997.0, 0.1, 2.0),
            vec![0.0; RATE * 3],
            tone(997.0, 0.1, 2.0),
        ];
        let paused = measure(&paused.concat()).unwrap();
        assert!((paused + 23.01).abs() < 0.5, "{paused}");
        let deep = measure(&tone(30.0, 1.0, 2.0)).unwrap();
        assert!(deep < -8.0, "{deep}");
        assert_eq!(measure(&[]), None);
        assert_eq!(measure(&[0.0; RATE]), None);
    }

    #[test]
    fn voi_01_every_sentence_becomes_equally_loud() {
        for high in [0.02, 0.1, 0.9] {
            let mut sound = tone(400.0, high, 1.0);
            level(&mut sound);
            let measured = measure(&sound).unwrap();
            assert!((measured - LOUDNESS).abs() < 0.1, "{high}: {measured}");
        }
        let mut soft = tone(400.0, 0.001, 1.0);
        level(&mut soft);
        assert!(
            soft.iter().all(|one| one.abs() < 0.0081),
            "it is not made into noise"
        );
    }
}
