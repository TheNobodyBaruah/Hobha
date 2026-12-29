use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Avatar;

/// How an agent sounds (AGT-01, VOI-01). The name in the database says first who makes the voice, so that others can
/// be added later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum Voice {
    #[serde(rename = "kokoro/af_heart")]
    Heart,
    #[serde(rename = "kokoro/af_bella")]
    Bella,
    #[serde(rename = "kokoro/af_nicole")]
    Nicole,
    #[serde(rename = "kokoro/af_aoede")]
    Aoede,
    #[serde(rename = "kokoro/af_kore")]
    Kore,
    #[serde(rename = "kokoro/af_sarah")]
    Sarah,
    #[serde(rename = "kokoro/bf_emma")]
    Emma,
    #[serde(rename = "kokoro/am_fenrir")]
    Fenrir,
    #[serde(rename = "kokoro/am_michael")]
    Michael,
    #[serde(rename = "kokoro/am_puck")]
    Puck,
}

impl Voice {
    pub const ALL: [Voice; 10] = [
        Voice::Heart,
        Voice::Bella,
        Voice::Nicole,
        Voice::Aoede,
        Voice::Kore,
        Voice::Sarah,
        Voice::Emma,
        Voice::Fenrir,
        Voice::Michael,
        Voice::Puck,
    ];
}

/// How fast all voices speak (VOI-06).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Speed {
    #[serde(rename = "0.8")]
    Slower,
    #[default]
    #[serde(rename = "1")]
    Usual,
    #[serde(rename = "1.2")]
    Faster,
    #[serde(rename = "1.5")]
    Fastest,
}

impl Speed {
    pub const ALL: [Speed; 4] = [Speed::Slower, Speed::Usual, Speed::Faster, Speed::Fastest];

    /// How many times as fast as usual.
    #[must_use]
    pub fn times(self) -> f32 {
        match self {
            Speed::Slower => 0.8,
            Speed::Usual => 1.0,
            Speed::Faster => 1.2,
            Speed::Fastest => 1.5,
        }
    }
}

impl Avatar {
    /// The voice of an agent whose voice the user did not choose. New conversations take the creatures in their order,
    /// so the first ones have the voices that differ most.
    #[must_use]
    pub fn usual_voice(self) -> Voice {
        match self {
            Avatar::Emberling => Voice::Puck,
            Avatar::Dewdrop => Voice::Heart,
            Avatar::Sproutkin => Voice::Emma,
            Avatar::Voltkit => Voice::Fenrir,
            Avatar::Pebblepuff => Voice::Sarah,
            Avatar::Frostpip => Voice::Kore,
            Avatar::Wispling => Voice::Nicole,
            Avatar::Petalmoth => Voice::Bella,
            Avatar::Clankcub => Voice::Michael,
            Avatar::Starlet => Voice::Aoede,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// No conversation has the same creature twice, so no two agents begin with the same voice.
    #[test]
    fn voi_01_every_creature_has_a_voice_of_its_own() {
        let voices: HashSet<Voice> = Avatar::ALL.map(Avatar::usual_voice).into();
        assert_eq!(voices, HashSet::from(Voice::ALL));
        assert_eq!(voices.len(), 10);
    }

    #[test]
    fn voi_06_the_saved_speed_says_how_fast_it_is() {
        for speed in Speed::ALL {
            let name = serde_json::to_string(&speed).unwrap();
            assert_eq!(name, format!("\"{}\"", speed.times()));
        }
        assert_eq!(Speed::default().times(), 1.0);
    }

    /// These names are in the database, so they never change.
    #[test]
    fn voi_01_the_saved_name_says_who_makes_the_voice() {
        for voice in Voice::ALL {
            let name = serde_json::to_string(&voice).unwrap();
            assert!(name.starts_with("\"kokoro/"), "{name}");
        }
    }
}
