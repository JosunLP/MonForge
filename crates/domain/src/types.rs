use serde::{Deserialize, Serialize};

/// Elemental types. Availability depends on the rule profile:
/// `Dark` and `Steel` exist from generation 2, `Fairy` from generation 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    Normal,
    Fire,
    Water,
    Electric,
    Grass,
    Ice,
    Fighting,
    Poison,
    Ground,
    Flying,
    Psychic,
    Bug,
    Rock,
    Ghost,
    Dragon,
    Dark,
    Steel,
    Fairy,
}

impl Type {
    pub const ALL: [Type; 18] = [
        Type::Normal,
        Type::Fire,
        Type::Water,
        Type::Electric,
        Type::Grass,
        Type::Ice,
        Type::Fighting,
        Type::Poison,
        Type::Ground,
        Type::Flying,
        Type::Psychic,
        Type::Bug,
        Type::Rock,
        Type::Ghost,
        Type::Dragon,
        Type::Dark,
        Type::Steel,
        Type::Fairy,
    ];

    /// Stable numeric index used for table lookups.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Generation 1–3 split moves into physical/special by type
    /// (concept §8.3, "Physisch/spezial-Zuordnung nach Regelprofil").
    pub const fn is_physical_by_type(self) -> bool {
        matches!(
            self,
            Type::Normal
                | Type::Fighting
                | Type::Poison
                | Type::Ground
                | Type::Flying
                | Type::Bug
                | Type::Rock
                | Type::Ghost
                | Type::Steel
        )
    }
}
