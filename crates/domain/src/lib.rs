//! # MonForge Domain
//!
//! Engine-independent domain model (concept §5.3, §8.1).
//!
//! *Definitions* (a species, a move) are strictly separated from *instances*
//! (an individual party member). Definitions are content and referenced by
//! stable, namespaced [`ContentId`]s; instances are save data.
//!
//! This crate contains no rendering, platform, or I/O code.

mod ability;
mod ai;
mod creature;
mod evolution;
mod field;
mod id;
mod item;
mod moves;
mod register;
mod species;
mod stats;
mod types;

pub use ability::{AbilityDef, AbilityEffect, Volatile};
pub use ai::AiPolicy;
pub use creature::{Creature, CreatureIdentity, Gender, MoveSlot, NonVolatileStatus, Origin};
pub use evolution::{
    DayPhase, EvolutionCondition, EvolutionMethod, EvolutionSpawn, EvolutionTrigger, StatRelation,
    TimeOfDay,
};
pub use field::{Hazard, Screen, Weather};
pub use id::{ContentId, ContentIdError};
pub use item::{
    BallBonus, BattleSetting, CatchEffect, Charm, HeldEffect, ItemCategory, ItemDef, Rod, UseEffect,
};
pub use moves::{
    FieldMove, MoveCategory, MoveDef, MoveEffect, MoveTarget, StatChange, StatusChance, Vanish,
};
pub use register::CreatureRegister;
pub use species::{EggGroup, GrowthRate, SpeciesDef};
pub use stats::{BattleStat, Nature, Stat, StatBlock};
pub use types::Type;

/// Read access to content definitions. Implemented by content packs and
/// test fixtures; consumed by rules and battle code.
pub trait Dex {
    fn species(&self, id: &ContentId) -> Option<&SpeciesDef>;
    fn move_def(&self, id: &ContentId) -> Option<&MoveDef>;
    fn ability(&self, _id: &ContentId) -> Option<&AbilityDef> {
        None
    }
    fn item(&self, _id: &ContentId) -> Option<&ItemDef> {
        None
    }
    /// The species that evolves into `id`, if any.
    fn pre_evolution(&self, _id: &ContentId) -> Option<ContentId> {
        None
    }
    /// Localised text for a key such as `species.emberkit` in the active
    /// language.
    fn text(&self, _key: &str) -> Option<&str> {
        None
    }
}
