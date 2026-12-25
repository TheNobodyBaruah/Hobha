use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The ten creatures of PRD section 7.8 (AGT-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Avatar {
    Emberling,
    Dewdrop,
    Sproutkin,
    Voltkit,
    Pebblepuff,
    Frostpip,
    Wispling,
    Petalmoth,
    Clankcub,
    Starlet,
}

impl Avatar {
    pub const ALL: [Avatar; 10] = [
        Avatar::Emberling,
        Avatar::Dewdrop,
        Avatar::Sproutkin,
        Avatar::Voltkit,
        Avatar::Pebblepuff,
        Avatar::Frostpip,
        Avatar::Wispling,
        Avatar::Petalmoth,
        Avatar::Clankcub,
        Avatar::Starlet,
    ];
}
