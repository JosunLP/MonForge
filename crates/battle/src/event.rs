use crate::{Outcome, SideId};
use monforge_domain::{BattleStat, ContentId, NonVolatileStatus};
use monforge_rules::Effectiveness;
use serde::{Deserialize, Serialize};

/// Semantic battle events. Presentation layers map these to animation,
/// audio and UI; the simulation never depends on them being shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum BattleEvent {
    TurnStarted {
        turn: u32,
    },
    SwitchedIn {
        side: SideId,
        party: u8,
        species: ContentId,
        hp: u16,
        max_hp: u16,
    },
    MoveUsed {
        side: SideId,
        move_id: ContentId,
    },
    Struggled {
        side: SideId,
    },
    NoTarget {
        side: SideId,
    },
    Missed {
        side: SideId,
    },
    NoEffect {
        target: SideId,
    },
    Damaged {
        target: SideId,
        amount: u16,
        hp: u16,
        critical: bool,
        effectiveness: Effectiveness,
    },
    HitCount {
        hits: u8,
    },
    Healed {
        side: SideId,
        amount: u16,
        hp: u16,
    },
    Recoil {
        side: SideId,
        amount: u16,
        hp: u16,
    },
    StatusApplied {
        side: SideId,
        status: NonVolatileStatus,
    },
    StatusFailed {
        side: SideId,
    },
    StageChanged {
        side: SideId,
        stat: BattleStat,
        delta: i8,
        stage: i8,
    },
    StageUnchanged {
        side: SideId,
        stat: BattleStat,
    },
    FastAsleep {
        side: SideId,
    },
    WokeUp {
        side: SideId,
    },
    FrozenSolid {
        side: SideId,
    },
    Thawed {
        side: SideId,
    },
    FullyParalyzed {
        side: SideId,
    },
    Flinched {
        side: SideId,
    },
    ResidualDamage {
        side: SideId,
        status: NonVolatileStatus,
        amount: u16,
        hp: u16,
    },
    Fainted {
        side: SideId,
        party: u8,
    },
    ExperienceGained {
        side: SideId,
        party: u8,
        amount: u32,
    },
    LevelUp {
        side: SideId,
        party: u8,
        level: u8,
    },
    MoveLearned {
        side: SideId,
        party: u8,
        move_id: ContentId,
    },
    MoveNotLearned {
        side: SideId,
        party: u8,
        move_id: ContentId,
    },
    FleeFailed {
        side: SideId,
    },
    BattleEnded {
        outcome: Outcome,
    },
}
