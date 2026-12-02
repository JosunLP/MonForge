use crate::{ContentId, EvolutionCondition, EvolutionMethod, EvolutionTrigger, StatBlock, Type};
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
    /// Shorthand for a plain level-up evolution; equivalent to an entry in
    /// `evolutions` with trigger `level_up` and condition `min_level`.
    #[serde(default)]
    pub evolves_at_level: Option<(u8, ContentId)>,
    /// Evolution methods, checked in order (concept §8.8).
    #[serde(default)]
    pub evolutions: Vec<EvolutionMethod>,
}

impl SpeciesDef {
    /// All evolution methods, the `evolves_at_level` shorthand first.
    pub fn evolution_methods(&self) -> Vec<EvolutionMethod> {
        let mut all = Vec::with_capacity(self.evolutions.len() + 1);
        if let Some((level, into)) = &self.evolves_at_level {
            all.push(EvolutionMethod {
                into: into.clone(),
                trigger: EvolutionTrigger::LevelUp,
                conditions: vec![EvolutionCondition::MinLevel { level: *level }],
            });
        }
        all.extend(self.evolutions.iter().cloned());
        all
    }
}
