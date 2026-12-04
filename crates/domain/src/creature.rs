use crate::{ContentId, Nature, StatBlock};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
    Genderless,
}

/// Major status conditions that persist outside of battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonVolatileStatus {
    Burn,
    Freeze,
    Paralysis,
    Poison,
    BadPoison,
    Sleep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveSlot {
    pub id: ContentId,
    pub pp: u8,
    pub max_pp: u8,
}

/// Origin and capture data (concept §8.1).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Origin {
    pub original_trainer: String,
    pub trainer_id: u32,
    pub met_location: Option<ContentId>,
    pub met_level: u8,
    pub ball: Option<ContentId>,
    /// Language of the game the creature comes from (Masuda-like breeding
    /// bonus, generation 4+); `None` for the player's own game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// Individual identity bits that never change after creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureIdentity {
    /// 32-bit personality value.
    pub personality: u32,
    pub gender: Gender,
    pub nature: Nature,
    pub shiny: bool,
}

/// An individual creature instance (save data).
///
/// `ivs` hold IVs (0–31, gen 3+) or DVs (0–15, gen 1–2); `evs` hold EVs
/// (0–252) or stat experience (0–65535). Interpretation is decided by the
/// active rule profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creature {
    pub species: ContentId,
    pub nickname: Option<String>,
    pub level: u8,
    pub experience: u32,
    pub identity: CreatureIdentity,
    pub ivs: StatBlock,
    pub evs: StatBlock,
    pub current_hp: u16,
    pub status: Option<NonVolatileStatus>,
    pub moves: Vec<MoveSlot>,
    /// Ability (generation 3+).
    #[serde(default)]
    pub ability: Option<ContentId>,
    pub held_item: Option<ContentId>,
    pub friendship: u8,
    pub origin: Origin,
}

impl Creature {
    pub fn is_fainted(&self) -> bool {
        self.current_hp == 0
    }
}
