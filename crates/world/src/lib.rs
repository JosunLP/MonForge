//! # MonForge World
//!
//! Engine-independent overworld core (concept §8.7, §8.10, §8.11, §10):
//! tile maps, grid movement with collisions, warps between maps, wild
//! encounters in tall grass, trainers with line of sight and data-driven
//! event scripts with flags.
//!
//! Everything is deterministic: random checks use the save game's
//! [`monforge_rules::Rng`], so a replayed input sequence gives the same
//! encounters.

mod clock;
mod map;
pub mod script;
mod state;
mod trainer;

pub use clock::{DAYS_PER_SEASON, GameClock, Season, Weekday};
pub use map::{
    Connection, Direction, EncounterMethod, EncounterRules, EncounterSlot, EncounterTable,
    LeadEncounter, MapDef, NpcDef, Point, Tile, Warp, swarm_map,
};
pub use script::{ChoiceOption, Compare, Op, ScriptContext, ScriptRunner, Step};
pub use state::{MapSource, StepOutcome, WorldState};
pub use trainer::{BattleOrigin, TrainerDef, TrainerMember};
