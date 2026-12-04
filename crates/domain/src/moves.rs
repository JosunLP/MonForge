use crate::{BattleStat, ContentId, Hazard, NonVolatileStatus, Screen, Type, Weather};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveCategory {
    Physical,
    Special,
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveTarget {
    /// One selected creature other than the user (adjacent opponents by
    /// default).
    Opponent,
    /// The user itself.
    User,
    /// Every opposing creature (spread move).
    AllOpponents,
    /// Every other creature on the field, allies included (spread move).
    AllOthers,
    /// The user's ally (doubles); fails in single battles.
    Ally,
    /// The field itself (weather and other field effects).
    Field,
}

impl MoveTarget {
    /// Whether the move may hit more than one creature.
    pub const fn is_spread(self) -> bool {
        matches!(self, MoveTarget::AllOpponents | MoveTarget::AllOthers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatChange {
    pub stat: BattleStat,
    pub stages: i8,
    /// Applies to the user instead of the target.
    #[serde(default)]
    pub to_user: bool,
    /// Chance in percent; 100 = guaranteed.
    #[serde(default = "hundred")]
    pub chance: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusChance {
    pub status: NonVolatileStatus,
    #[serde(default = "hundred")]
    pub chance: u8,
}

const fn hundred() -> u8 {
    100
}

/// Where a charging creature is out of reach (fly-, dig- and dive-like,
/// concept §8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vanish {
    /// High in the air.
    Air,
    /// Underground.
    Underground,
    /// Under water (Gen 3+).
    Underwater,
}

/// Reusable effect building blocks (concept §8.4). Special mechanics are
/// implemented by dedicated handlers in the battle crate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MoveEffect {
    StatChange(StatChange),
    Status(StatusChance),
    /// Heal the user by `numerator/denominator` of the damage dealt.
    Drain {
        numerator: u8,
        denominator: u8,
    },
    /// User takes `numerator/denominator` of the damage dealt.
    Recoil {
        numerator: u8,
        denominator: u8,
    },
    /// Heal the user by `numerator/denominator` of its maximum HP.
    Heal {
        numerator: u8,
        denominator: u8,
    },
    /// Hits between `min` and `max` times.
    MultiHit {
        min: u8,
        max: u8,
    },
    /// Increased critical-hit stage.
    HighCrit,
    /// Flinches the target with the given chance in percent.
    Flinch {
        chance: u8,
    },
    /// Confuses the target with the given chance in percent (concept
    /// §8.3, temporary condition).
    Confuse {
        #[serde(default = "hundred")]
        chance: u8,
    },
    /// Makes a target of the opposite gender fall in love with the user
    /// (Gen 2+).
    Attract,
    /// Puts up a screen on the user's side.
    SetScreen {
        screen: Screen,
    },
    /// Lays an entry hazard on the opposing side.
    SetHazard {
        hazard: Hazard,
    },
    /// After hitting, removes the entry hazards on the user's side and
    /// frees the user from partial traps and leech seed (Gen 2+,
    /// rapid-spin-like).
    ClearHazards,
    /// Clears the target's side of the field (Gen 4+, defog-like):
    /// reflect, light screen, mist and entry hazards; from Gen 6 also the
    /// entry hazards on the user's side. Tailwind stays. Combine with a
    /// `stat_change` for the evasion drop, listed first so mist still
    /// blocks the drop (concept §8.4).
    ClearField,
    /// Two-turn move: charges on the first turn and strikes on the next;
    /// the user cannot act otherwise in between. In `skip_in` weather it
    /// strikes at once (solar-beam-like in sun, concept §8.3).
    Charge {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skip_in: Option<crate::Weather>,
        /// While charging, the user is out of reach: moves miss it unless
        /// they reach that place (`hits_vanished`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vanish: Option<Vanish>,
    },
    /// Reaches creatures vanished to `vanish` (Gen 2+), with doubled
    /// power if `double` (gust-against-fly-like).
    HitsVanished {
        vanish: Vanish,
        #[serde(default)]
        double: bool,
    },
    /// Raises the user's critical-hit chance until it leaves the field
    /// (focus-energy-like): Gen 1 4× the threshold (quartered instead
    /// with the historic-extended bug), Gen 2 +1 stage, Gen 3+ +2 stages
    /// (concept §8.3).
    FocusEnergy,
    /// Strikes a target that is switching out before it leaves, with
    /// doubled power (Gen 2+, pursuit-like, concept §8.3).
    Pursuit,
    /// Knocks off the target's held item for the rest of the battle
    /// (Gen 3+; Gen 6+ with 1.5× power when there is an item).
    KnockOff,
    /// Takes the target's held item if the user holds none (Gen 2+).
    StealItem,
    /// Swaps the held items of user and target (Gen 3+).
    SwapItems,
    /// Accuracy in the given weather (`None` never misses), e.g. a
    /// thunder move that always hits in rain.
    WeatherAccuracy {
        weather: Weather,
        #[serde(default)]
        accuracy: Option<u8>,
    },
    /// Power in percent in the given weather, e.g. a solar move at 50 in
    /// rain.
    WeatherPower {
        weather: Weather,
        percent: u16,
    },
    /// Takes the type of the active weather with double power (Gen 3+).
    WeatherBall,
    /// Heals the user depending on the weather (Gen 2+): half without
    /// weather, more in sun, a quarter in other weather.
    WeatherHeal,
    /// Seeds the target: it loses HP at the end of every turn and the
    /// creature at the user's position heals by that amount. Grass types
    /// are immune.
    LeechSeed,
    /// Disables a move of the target for several turns: a random one in
    /// Gen 1, the last one it used from Gen 2 (concept §8.3).
    Disable,
    /// The target cannot use status moves for a few turns (Gen 3+).
    Taunt,
    /// The target cannot use the same move twice in a row (Gen 3+).
    Torment,
    /// While the user stays on the field, opponents cannot use moves the
    /// user also knows (Gen 3+).
    Imprison,
    /// Ghost users pay half their HP to curse the target (1/4 HP per
    /// turn); others raise Attack and Defense and lower Speed (Gen 2+).
    Curse,
    /// Traps the target for several turns, hurting it at the end of each
    /// turn; it cannot switch or flee (Gen 2+).
    Trap,
    /// The target cannot switch or flee while the user stays on the field
    /// (Gen 2+).
    BlockEscape,
    /// After hitting, the user switches out for a reserve chosen with the
    /// action (first reserve if none was chosen), even when trapped
    /// (Gen 4+, u-turn-like).
    Pivot,
    /// The user plants roots: it heals 1/16 of its max HP at the end of
    /// each turn and cannot switch, flee or be forced out while it stays
    /// on the field (Gen 3+, ingrain-like).
    Root,
    /// Forces the target out: ends single wild battles, switches in a
    /// random reserve in trainer battles (Gen 2+; fails there in Gen 1).
    ForceSwitch,
    /// Suppresses the target's ability until it leaves the field (Gen 4+).
    SuppressAbility,
    /// Swaps the abilities of user and target until they leave the field
    /// (Gen 3+).
    SwapAbilities,
    /// Replaces the target's ability until it leaves the field (Gen 4+).
    SetAbility {
        ability: ContentId,
    },
    /// Sets the field weather for five turns.
    SetWeather {
        weather: Weather,
    },
}

/// A move definition (content).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveDef {
    pub id: ContentId,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    pub category: MoveCategory,
    /// Base power; 0 for status moves.
    #[serde(default)]
    pub power: u16,
    /// Accuracy in percent; `None` never misses.
    #[serde(default)]
    pub accuracy: Option<u8>,
    pub pp: u8,
    #[serde(default)]
    pub priority: i8,
    #[serde(default = "default_target")]
    pub target: MoveTarget,
    #[serde(default)]
    pub makes_contact: bool,
    /// Sound-based move; blocked by sound immunity (concept §8.4).
    #[serde(default, skip_serializing_if = "is_false")]
    pub sound: bool,
    #[serde(default)]
    pub effects: Vec<MoveEffect>,
    /// Use outside battle (concept §8.10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<FieldMove>,
}

/// What a move does in the overworld (concept §8.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldMove {
    /// Lets the player travel across water.
    Surf,
    /// Cuts down small trees.
    Cut,
    /// Lets the player push boulders until the map changes.
    Strength,
    /// Breaks cracked rocks; a wild creature may hide behind one (Gen 2+).
    RockSmash,
    /// Shakes a tree; a wild creature may fall out (Gold/Silver, Crystal,
    /// HeartGold/SoulSilver).
    Headbutt,
    /// Flies to a visited map with a landing point; only from outdoor maps.
    Fly,
    /// Returns to the last healing place; only from outdoor maps.
    Teleport,
    /// Climbs up or rides down a waterfall while surfing (Gen 2+).
    Waterfall,
    /// Lights a dark map until the player leaves it (Gen 1–4).
    Flash,
}

const fn default_target() -> MoveTarget {
    MoveTarget::Opponent
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}
