//! # MonForge Battle
//!
//! Headless, deterministic battle simulation (concept §5.1, §8.2–8.5).
//!
//! The engine validates actions, mutates state and emits semantic
//! [`BattleEvent`]s. It never renders, animates or waits: the runtime
//! visualises the event stream, and tests/servers can run it without any
//! presentation layer.
//!
//! Implemented so far: single and double battles (wild and trainer) with
//! position-based targeting and spread moves, priority and speed ordering,
//! accuracy/evasion, critical hits, the generation-specific damage
//! formulas, non-volatile status conditions, stat stages, weather, the
//! effect building blocks of [`monforge_domain::MoveEffect`], data-driven
//! abilities and held items, bag items (medicine, battle items, capture),
//! switching, fleeing, fainting/replacement and experience with level-up.

pub mod ai;
mod engine;
mod event;

pub use engine::{
    Action, ActionError, Battle, BattleError, BattleFormat, BattleKind, Combatant, Outcome,
    Position, SIDES, Side, SideId,
};
pub use event::{BattleEvent, MoveBlock};
