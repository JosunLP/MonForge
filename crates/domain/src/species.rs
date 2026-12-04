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

/// Breeding compatibility groups (concept §8.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EggGroup {
    Monster,
    Water1,
    Water2,
    Water3,
    Bug,
    Flying,
    Field,
    Fairy,
    Grass,
    HumanLike,
    Mineral,
    Amorphous,
    Dragon,
    /// Breeds with every breedable species (a universal partner).
    Ditto,
    /// Cannot breed.
    Undiscovered,
}

fn default_egg_cycles() -> u8 {
    20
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
    /// Breeding groups; empty means the species cannot breed.
    #[serde(default)]
    pub egg_groups: Vec<EggGroup>,
    /// Egg cycles until an egg of this species hatches.
    #[serde(default = "default_egg_cycles")]
    pub egg_cycles: u8,
    /// Moves an offspring can inherit from a parent (concept §8.9).
    #[serde(default)]
    pub egg_moves: Vec<ContentId>,
    /// Baby species only (generation 3+): an egg hatches as this species
    /// only if a parent holds this item (incense-like); otherwise it hatches
    /// as the species it evolves into (concept §8.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breed_item: Option<ContentId>,
    /// Moves this species can learn from move-teaching items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machine_moves: Vec<ContentId>,
    /// Moves a move tutor can teach this species (concept §8.3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tutor_moves: Vec<ContentId>,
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
                spawn: None,
            });
        }
        all.extend(self.evolutions.iter().cloned());
        all
    }
}
