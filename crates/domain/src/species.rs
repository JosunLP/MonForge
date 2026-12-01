use crate::{ContentId, StatBlock, Type};
use serde::{Deserialize, Serialize};

/// Experience growth curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthRate {
    Erratic,
    Fast,
    MediumFast,
    MediumSlow,
    Slow,
    Fluctuating,
}

/// A species definition (content). Not to be confused with an individual
/// [`crate::Creature`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesDef {
    pub id: ContentId,
    /// Localisation key for the display name.
    pub name: String,
    pub types: Vec<Type>,
    pub base_stats: StatBlock,
    pub growth_rate: GrowthRate,
    /// Base experience yield.
    pub base_exp: u16,
    /// Capture rate 0–255.
    pub catch_rate: u8,
    /// Female ratio in eighths (0–8); `None` for genderless species.
    #[serde(default)]
    pub female_eighths: Option<u8>,
    /// Moves learned by level: `(level, move)`.
    #[serde(default)]
    pub learnset: Vec<(u8, ContentId)>,
    /// Possible abilities (generation 3+); the personality value picks one.
    #[serde(default)]
    pub abilities: Vec<ContentId>,
    /// Simple level-based evolutions (further triggers are modelled by
    /// the evolution module).
    #[serde(default)]
    pub evolves_at_level: Option<(u8, ContentId)>,
}
