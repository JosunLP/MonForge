use crate::{BattleStat, ContentId, NonVolatileStatus, Type};
use serde::{Deserialize, Serialize};

/// Bag pocket / item category (concept §8.12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Medicine,
    Ball,
    Battle,
    Held,
    Berry,
    Key,
    Other,
}

/// Effects of using an item from the bag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UseEffect {
    /// Restores a fixed amount of HP; `None` restores fully.
    HealHp {
        #[serde(default)]
        amount: Option<u16>,
    },
    /// Cures a status; `None` cures every status.
    CureStatus {
        #[serde(default)]
        status: Option<NonVolatileStatus>,
    },
    /// Revives a fainted creature with `1/denominator` of its HP.
    Revive { denominator: u8 },
    /// Restores PP of every move.
    RestorePp { amount: u8 },
    /// Raises the active creature's critical-hit chance like focus energy
    /// (dire-hit-like, battle only).
    Focus,
    /// Raises a stat stage of the active creature (battle only).
    StatBoost { stat: BattleStat, stages: i8 },
    /// A capture device. `modifier` in 4096ths (4096 = 1×); `None` always
    /// catches.
    Ball {
        #[serde(default)]
        modifier: Option<u32>,
        /// Conditions that replace `modifier` with a higher one; the best
        /// applicable bonus wins (concept §8.6).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        bonus: Vec<BallBonus>,
        /// Effects on the creature once it is caught (concept §8.6).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        after_catch: Vec<CatchEffect>,
    },
    /// Triggers a `use_item` evolution of the target (outside battle only).
    Evolve,
    /// Fishing rod: tries the map's encounter table for this rod when the
    /// player faces water (outside battle only, concept §8.7).
    Fish { rod: Rod },
    /// Keeps weaker wild creatures away for `steps` steps (concept §8.7).
    Repel { steps: u16 },
    /// Gets on or off a bike on outdoor maps (concept §8.10).
    Bike,
    /// No effect of its own: only the item's friendship change (treats).
    Treat,
    /// Teaches a move to species listing it in `machine_moves` (outside
    /// battle). Used up in Gen 1–4 unless `reusable` (hidden-machine-like);
    /// never used up from Gen 5 (concept §8.12).
    TeachMove {
        r#move: ContentId,
        #[serde(default, skip_serializing_if = "is_false")]
        reusable: bool,
    },
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// A condition under which a ball uses another catch modifier (in
/// 4096ths, concept §8.6). Bonuses are typed building blocks; the concrete
/// numbers per edition come from the content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BallBonus {
    /// The target has one of `types` (net-ball-like).
    TargetType { types: Vec<Type>, modifier: u32 },
    /// Thrown in the first turn of the battle (quick-ball-like).
    FirstTurn { modifier: u32 },
    /// `4096 + per_turn × elapsed turns`, at most `max` (timer-ball-like).
    Turns { per_turn: u32, max: u32 },
    /// `per_level × (level − target level)` while the target is below
    /// `level`, at least 1× (nest-ball-like).
    LowLevel { level: u8, per_level: u32 },
    /// The battle takes place in one of `settings` (dusk/dive-ball-like).
    Setting {
        settings: Vec<BattleSetting>,
        modifier: u32,
    },
    /// The target's species is already caught (repeat-ball-like).
    Caught { modifier: u32 },
}

/// What a ball does to the creature it caught.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CatchEffect {
    /// Restores HP and PP and cures the status (heal-ball-like).
    Heal,
    /// Sets the friendship to `value` (friend-ball-like, Gen 2+).
    Friendship { value: u8 },
    /// Lasting: every friendship gain of a creature caught in this ball is
    /// `amount` points higher (luxury-ball-like, Gen 3+).
    FriendshipBonus { amount: u8 },
}

/// Where and when a battle takes place, as far as rules care (concept
/// §8.6). The caller of the battle sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleSetting {
    /// Night time.
    Night,
    /// A cave encounter.
    Cave,
    /// On or under water: surfing or fishing.
    Water,
}

/// Fishing rod quality; each has its own encounter table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rod {
    Old,
    Good,
    Super,
}

/// Trigger thresholds for consumable held items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HeldEffect {
    /// Boosts moves of a type by `percent`.
    TypeBoost {
        #[serde(rename = "type")]
        ty: Type,
        percent: u8,
    },
    /// Heals `1/denominator` of max HP at the end of every turn.
    Leftovers { denominator: u8 },
    /// Consumed when HP falls to ≤ 1/2: heals a fixed amount or, with
    /// `denominator`, a fraction of max HP.
    PinchHeal {
        #[serde(default)]
        amount: Option<u16>,
        #[serde(default)]
        denominator: Option<u8>,
    },
    /// Consumed to cure a status; `None` cures every status.
    StatusBerry {
        #[serde(default)]
        status: Option<NonVolatileStatus>,
    },
    /// 1.5× to the stat, but locks the holder into its first move.
    Choice { stat: BattleStat },
    /// 1.3× damage, user loses 1/10 max HP per damaging hit.
    LifeOrb,
    /// Survives a hit from full HP with 1 HP; consumed.
    FocusSash,
    /// Raises the critical-hit stage by one.
    ScopeLens,
    /// The holder always escapes from wild battles (smoke-ball-like).
    Escape,
    /// The holder can switch out even when trapped (Gen 4+).
    FreeSwitch,
    /// Friendship gains of the holder are scaled to `percent` (e.g. 150,
    /// soothe-bell-like, Gen 3+).
    FriendshipBoost { percent: u16 },
    /// Breeding: passes the holder's nature on (concept §8.9).
    BreedNature,
    /// Breeding: passes the holder's IV/DV of `stat` on.
    BreedStat { stat: crate::Stat },
    /// Breeding: `count` IVs are inherited instead of three.
    BreedIvCount { count: u8 },
    /// More experience for the holder (lucky-egg-like, Gen 2+): +percent.
    ExpBoost { percent: u16 },
}

/// An item definition (content).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: ContentId,
    pub name: String,
    pub category: ItemCategory,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub usable_in_battle: bool,
    #[serde(default)]
    pub use_effect: Option<UseEffect>,
    #[serde(default)]
    pub held: Vec<HeldEffect>,
    /// Friendship change when used on a creature outside battle (Gen 2+),
    /// e.g. vitamins (+) or bitter medicine (−).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub friendship: i16,
    /// Passive effects while the item is in the bag (key items).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charms: Vec<Charm>,
}

/// A passive effect of carrying an item in the bag (concept §8.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Charm {
    /// Raises the daycare egg chance (oval-charm-like, Black 2/White 2+).
    Eggs,
    /// Two extra shiny rolls for wild creatures and eggs (Black 2/White 2+).
    Shiny,
}

fn is_zero(n: &i16) -> bool {
    *n == 0
}
