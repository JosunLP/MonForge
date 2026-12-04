use serde::{Deserialize, Serialize};

/// Field-wide weather (generation 2+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Rain,
    Sun,
    Sandstorm,
    /// Available from generation 3.
    Hail,
}

/// Damage-reducing screens on one side of the field (concept §8.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    /// Against physical moves.
    Reflect,
    /// Against special moves.
    LightScreen,
    /// Opponents cannot lower the stats of this side.
    Mist,
    /// Gen 4+: doubles the speed of this side.
    Tailwind,
}

/// Entry hazards on one side of the field (concept §8.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hazard {
    /// Gen 2+: damages grounded creatures on entry (layers from Gen 3).
    Spikes,
    /// Gen 4+: rock-type damage on entry, scaled by effectiveness.
    StealthRock,
    /// Gen 4+: poisons grounded creatures on entry (badly with two
    /// layers); a grounded poison type entering absorbs them.
    ToxicSpikes,
}
