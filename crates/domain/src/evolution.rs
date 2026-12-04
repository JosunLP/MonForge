//! Evolution methods as content (concept §8.8).

use crate::{ContentId, Gender, Type};
use serde::{Deserialize, Serialize};

/// What starts an evolution check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EvolutionTrigger {
    /// Checked after the creature gained a level.
    LevelUp,
    /// An item (e.g. an evolution stone) is used on the creature.
    UseItem { item: ContentId },
    /// The creature is traded.
    Trade,
}

/// Time of day (generation 2+ clock).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeOfDay {
    Morning,
    Day,
    Night,
}

impl TimeOfDay {
    /// Generation 2 boundaries: morning 4:00–9:59, day 10:00–17:59, night
    /// 18:00–3:59.
    pub const fn from_hour(hour: u8) -> Self {
        match hour % 24 {
            4..=9 => Self::Morning,
            10..=17 => Self::Day,
            _ => Self::Night,
        }
    }

    /// Morning counts as day for day/night conditions.
    pub const fn is_daytime(self) -> bool {
        !matches!(self, Self::Night)
    }
}

/// Day or night, as used by evolution conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayPhase {
    Day,
    Night,
}

/// Relation of attack to defense (concept §8.8, stat-based branches).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatRelation {
    AttackHigher,
    DefenseHigher,
    Equal,
}

/// An additional requirement of an evolution method. All conditions of a
/// method must hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EvolutionCondition {
    MinLevel {
        level: u8,
    },
    /// Friendship (generation 2+), 0–255.
    MinFriendship {
        value: u8,
    },
    /// Requires the generation 2+ clock.
    TimeOfDay {
        phase: DayPhase,
    },
    KnowsMove {
        r#move: ContentId,
    },
    /// Knows a move of this type (generation 4+ style).
    KnowsMoveOfType {
        r#type: Type,
    },
    /// The creature is on this map (or any map with this prefix ending in `*`).
    AtLocation {
        map: String,
    },
    Gender {
        gender: Gender,
    },
    /// Holds this item; the item is consumed by the evolution.
    HoldsItem {
        item: ContentId,
    },
    /// Another party member of this species is present.
    PartyHas {
        species: ContentId,
    },
    /// Another party member of this type is present.
    PartyHasType {
        r#type: Type,
    },
    Stats {
        relation: StatRelation,
    },
    /// Personality branch (generation 3+): `(personality >> 16) % 10 < 5`.
    PersonalityLow,
    /// Personality branch (generation 3+): `(personality >> 16) % 10 >= 5`.
    PersonalityHigh,
    /// The trade partner is this species (paired trade evolutions, gen 5+).
    TradedFor {
        species: ContentId,
    },
    /// It is raining on the current map (overworld weather, gen 6+).
    Raining,
    /// The player holds the device upside down (gen 6+); the platform
    /// layer reports the orientation.
    UpsideDown,
}

/// One way a species can evolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionMethod {
    pub into: ContentId,
    pub trigger: EvolutionTrigger,
    #[serde(default)]
    pub conditions: Vec<EvolutionCondition>,
    /// An extra creature that joins the party when this evolution happens
    /// (generation 3+, shed-like; concept §8.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spawn: Option<EvolutionSpawn>,
}

/// An extra creature created by an evolution (generation 3+). It needs a free
/// party slot and, if `consumes_item` is set, one such item from the bag,
/// which becomes its ball (generation 4 style).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionSpawn {
    pub species: ContentId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumes_item: Option<ContentId>,
}
