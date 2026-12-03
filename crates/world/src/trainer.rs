use monforge_domain::{AiPolicy, ContentId};
use serde::{Deserialize, Serialize};

/// A party member of a trainer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainerMember {
    pub species: ContentId,
    pub level: u8,
    #[serde(default)]
    pub held_item: Option<ContentId>,
    /// Explicit moves; the level-up moves are used when empty.
    #[serde(default)]
    pub moves: Vec<ContentId>,
}

/// A trainer definition (content, concept §8.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainerDef {
    pub id: ContentId,
    /// Display name including the class, e.g. "Wanderer Ilse".
    pub name: String,
    pub party: Vec<TrainerMember>,
    /// Prize money for winning.
    #[serde(default)]
    pub reward: u32,
    /// Fights as a double battle when the party allows it.
    #[serde(default)]
    pub double: bool,
    /// Fights as a triple battle (Gen 5+) when the party allows it.
    #[serde(default)]
    pub triple: bool,
    /// Battle AI of the trainer (concept §8.5).
    #[serde(default)]
    pub ai: AiPolicy,
    /// Bag items the trainer may use in battle, one entry per use.
    #[serde(default)]
    pub items: Vec<ContentId>,
}

impl TrainerDef {
    /// Flag that records the trainer's defeat.
    pub fn defeat_flag(id: &ContentId) -> String {
        format!("trainer:{id}")
    }
}

/// Why a battle was started; decides what happens with its result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BattleOrigin {
    /// A wild encounter in the overworld.
    Wild,
    /// A trainer battle; winning sets the trainer's defeat flag.
    Trainer { trainer: ContentId },
    /// A practice battle outside the adventure (battle laboratory).
    Practice,
}
