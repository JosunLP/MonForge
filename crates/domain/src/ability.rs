use crate::{BattleStat, ContentId, NonVolatileStatus, Type, Weather};
use serde::{Deserialize, Serialize};

/// Reusable ability building blocks (concept §8.4). An ability is a list of
/// these; mechanics that cannot be expressed with them get dedicated
/// handlers in the battle crate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AbilityEffect {
    /// Immune to moves of a type; optionally heals `1/heal_denominator`
    /// of the maximum HP instead (absorb abilities).
    TypeImmunity {
        #[serde(rename = "type")]
        ty: Type,
        #[serde(default)]
        heal_denominator: Option<u8>,
    },
    /// Moves of `type` get 1.5× power while HP ≤ 1/3 (pinch abilities).
    PinchBoost {
        #[serde(rename = "type")]
        ty: Type,
    },
    /// Cannot receive the given status.
    StatusImmunity { status: NonVolatileStatus },
    /// Cannot receive the given temporary battle condition.
    VolatileImmunity { volatile: Volatile },
    /// Changes a stat stage of every adjacent opponent on switch-in.
    EntryStatChange { stat: BattleStat, stages: i8 },
    /// Sets the weather on switch-in.
    EntryWeather { weather: Weather },
    /// Attackers making contact may receive a status (`chance` in percent).
    ContactStatus {
        status: NonVolatileStatus,
        chance: u8,
    },
    /// Critical hits cannot occur against this creature.
    CritImmunity,
    /// Always escapes from wild battles (run-away-like).
    Escape,
    /// Cannot be forced off the field by roar-like moves (concept §8.4).
    Anchored,
    /// The held item cannot be knocked off, stolen or swapped away
    /// (sticky-hold-like, concept §8.12).
    HoldFast,
    /// Opponents cannot lower the listed stats (all stats when empty;
    /// clear-body- and hyper-cutter-like, concept §8.3). The creature's
    /// own moves still may.
    KeepStats {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stats: Vec<BattleStat>,
    },
    /// Outside battle, as the first party member: scales the wild
    /// encounter rate per step (percent; 50 halves, 200 doubles;
    /// stench-/illuminate-like, concept §8.7).
    EncounterRate { percent: u16 },
    /// Outside battle, as the first party member: half of the wild
    /// creatures appear at the highest level of their slot
    /// (hustle-/pressure-like, Emerald and Gen 4+, concept §8.7).
    EncounterHighLevel,
    /// Outside battle, as the first party member: wild creatures at least
    /// five levels below it are avoided half of the time
    /// (intimidate-/keen-eye-like, Emerald and Gen 4+, concept §8.7).
    EncounterAvoidWeak,
    /// Outside battle, as the first party member: scales the chance that
    /// something bites when fishing (percent, 100 = unchanged;
    /// sticky-hold-/suction-cups-like, Emerald and Gen 4+, concept §8.7).
    FishingBite { percent: u16 },
    /// Outside battle, as the first party member: half of the wild
    /// encounters are picked among the area's creatures of this type
    /// (static-/magnet-pull-like, Emerald and Gen 4+, concept §8.7).
    EncounterFavorType {
        #[serde(rename = "type")]
        ty: Type,
    },
    /// Immune to sound-based moves (soundproof-like).
    SoundImmunity,
    /// Adjacent opponents cannot switch or flee. Only opponents with one
    /// of `only_types` (if given) and none of `except_types` are held.
    TrapOpponents {
        #[serde(default)]
        only_types: Vec<Type>,
        #[serde(default)]
        except_types: Vec<Type>,
    },
    /// Same-type attack bonus is 2× instead of 1.5×.
    Adaptability,
    /// Moves with base power ≤ `max_power` get 1.5× power.
    Technician { max_power: u16 },
    /// Doubles speed in the given weather.
    WeatherSpeed { weather: Weather },
    /// Heals `1/denominator` of max HP at the end of each turn in the
    /// given weather and takes no damage from it (rain-dish- and
    /// ice-body-like, concept §8.3).
    WeatherHeal { weather: Weather, denominator: u8 },
    /// No recoil damage from the user's own moves.
    RockHead,
    /// Survives a hit from full HP with 1 HP (generation 5+ behaviour).
    Sturdy,
    /// Not damaged by sandstorm or hail.
    WeatherImmunity,
    /// Outside battle: eggs in the party hatch in half the cycles.
    FasterHatching,
}

/// Temporary battle conditions an ability can prevent (concept §8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Volatile {
    Confusion,
    Attraction,
    Flinch,
    Taunt,
}

/// An ability definition (content).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityDef {
    pub id: ContentId,
    /// Localisation key for the display name.
    pub name: String,
    #[serde(default)]
    pub effects: Vec<AbilityEffect>,
    /// Cannot be suppressed, swapped, overwritten or handed to another
    /// creature by ability moves (concept §8.4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
}

impl AbilityDef {
    pub fn has(&self, pred: impl Fn(&AbilityEffect) -> bool) -> bool {
        self.effects.iter().any(pred)
    }
}
