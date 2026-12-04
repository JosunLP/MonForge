use crate::{Outcome, Position, SideId};
use monforge_domain::{BattleStat, ContentId, Hazard, NonVolatileStatus, Screen, Weather};
use monforge_rules::Effectiveness;
use serde::{Deserialize, Serialize};

/// Semantic battle events. Presentation layers map these to animation,
/// audio and UI; the simulation never depends on them being shown.
///
/// Creatures on the field are addressed by [`Position`] (side and slot);
/// party-wide events use the side and the party index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum BattleEvent {
    TurnStarted {
        turn: u32,
    },
    SwitchedIn {
        pos: Position,
        party: u8,
        species: ContentId,
        hp: u16,
        max_hp: u16,
    },
    MoveUsed {
        pos: Position,
        move_id: ContentId,
    },
    Struggled {
        pos: Position,
    },
    /// The move had no valid target or failed.
    NoTarget {
        pos: Position,
    },
    Missed {
        pos: Position,
        target: Position,
    },
    NoEffect {
        target: Position,
    },
    AbilityActivated {
        pos: Position,
        ability: ContentId,
    },
    HeldItemActivated {
        pos: Position,
        item: ContentId,
    },
    Damaged {
        target: Position,
        amount: u16,
        hp: u16,
        critical: bool,
        effectiveness: Effectiveness,
    },
    /// Survived a hit with 1 HP (ability or held item).
    Endured {
        pos: Position,
    },
    HitCount {
        hits: u8,
    },
    Healed {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    Recoil {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    StatusApplied {
        pos: Position,
        status: NonVolatileStatus,
    },
    StatusCured {
        pos: Position,
        status: NonVolatileStatus,
    },
    StatusFailed {
        pos: Position,
    },
    StageChanged {
        pos: Position,
        stat: BattleStat,
        delta: i8,
        stage: i8,
    },
    StageUnchanged {
        pos: Position,
        stat: BattleStat,
    },
    FastAsleep {
        pos: Position,
    },
    WokeUp {
        pos: Position,
    },
    FrozenSolid {
        pos: Position,
    },
    Thawed {
        pos: Position,
    },
    FullyParalyzed {
        pos: Position,
    },
    Flinched {
        pos: Position,
    },
    /// The creature became confused.
    Confused {
        pos: Position,
    },
    /// A confused creature tries to act.
    IsConfused {
        pos: Position,
    },
    /// The confusion wore off.
    ConfusionEnded {
        pos: Position,
    },
    /// A confused creature hurt itself instead of moving.
    HurtItself {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    /// `pos` fell in love with `by`.
    Attracted {
        pos: Position,
        by: Position,
    },
    /// `pos` is in love with `by` and does not attack.
    ImmobilizedByLove {
        pos: Position,
        by: Position,
    },
    /// The infatuation ended (the other creature left).
    AttractionEnded {
        pos: Position,
    },
    /// A screen went up on a side.
    ScreenUp {
        side: u8,
        screen: Screen,
    },
    /// A screen wore off.
    ScreenDown {
        side: u8,
        screen: Screen,
    },
    /// The creature was seeded.
    Seeded {
        pos: Position,
    },
    /// The seed drained HP from `pos`; `to` is healed separately.
    SeedDrain {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    /// `pos` is trapped by `by`.
    Trapped {
        pos: Position,
        by: Position,
    },
    /// The trap hurt `pos` at the end of the turn.
    TrapDamage {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    /// The trap released `pos`.
    TrapEnded {
        pos: Position,
    },
    /// A move of `pos` was disabled.
    Disabled {
        pos: Position,
        move_id: ContentId,
    },
    /// The disabled move of `pos` can be used again.
    DisableEnded {
        pos: Position,
    },
    /// `pos` cannot use status moves for a while.
    Taunted {
        pos: Position,
    },
    /// The taunt of `pos` wore off.
    TauntEnded {
        pos: Position,
    },
    /// `pos` cannot use the same move twice in a row.
    Tormented {
        pos: Position,
    },
    /// `pos` cannot switch or flee while `by` stays on the field.
    EscapeBlocked {
        pos: Position,
        by: Position,
    },
    /// Opponents of `pos` cannot use moves `pos` knows.
    Imprisoned {
        pos: Position,
    },
    /// `pos` heads back after its pivot move to switch with a reserve.
    Pivoted {
        pos: Position,
    },
    /// Triple battle: the creature at `from` moved to the center `to`.
    ShiftedToCenter {
        from: Position,
        to: Position,
    },
    /// `pos` charges a two-turn move; it strikes next turn.
    Charging {
        pos: Position,
        move_id: ContentId,
    },
    /// `pos` is getting pumped: higher critical-hit chance.
    Focused {
        pos: Position,
    },
    /// `pos` planted its roots.
    Rooted {
        pos: Position,
    },
    /// `pos` absorbed nutrients through its roots at the end of the turn.
    RootHeal {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    /// The chosen move of `pos` could not be used.
    MoveBlocked {
        pos: Position,
        move_id: ContentId,
        reason: MoveBlock,
    },
    /// `pos` paid `amount` HP to curse `target`.
    CurseLaid {
        pos: Position,
        target: Position,
        amount: u16,
        hp: u16,
    },
    /// The curse hurt `pos` at the end of the turn.
    CurseDamage {
        pos: Position,
        amount: u16,
        hp: u16,
    },
    /// The creature was forced off the field.
    ForcedOut {
        pos: Position,
    },
    /// The creature's ability kept it from being forced off the field.
    Anchored {
        pos: Position,
    },
    /// The creature's ability kept its stats from being lowered.
    StatDropPrevented {
        pos: Position,
    },
    /// The creature's ability kept its held item in place.
    ItemHeldFast {
        pos: Position,
    },
    /// The creature's ability stopped working.
    AbilitySuppressed {
        pos: Position,
    },
    /// `pos` and `with` swapped their abilities.
    AbilitiesSwapped {
        pos: Position,
        with: Position,
    },
    /// The creature's ability was replaced for this battle.
    AbilityChanged {
        pos: Position,
        ability: ContentId,
    },
    /// The target's held item was knocked off.
    ItemKnockedOff {
        pos: Position,
        item: ContentId,
    },
    /// `pos` took `item` from `from`.
    ItemStolen {
        pos: Position,
        from: Position,
        item: ContentId,
    },
    /// `pos` and `with` swapped their held items.
    ItemsSwapped {
        pos: Position,
        with: Position,
    },
    /// An entry hazard was laid on a side (`layers` after this move).
    HazardSet {
        side: u8,
        hazard: Hazard,
        layers: u8,
    },
    /// Mist kept the stats of `pos` from being lowered.
    MistProtected {
        pos: Position,
    },
    /// The hazard was removed from the side.
    HazardCleared {
        side: u8,
        hazard: Hazard,
    },
    /// The leech seed on `pos` was removed.
    SeedCleared {
        pos: Position,
    },
    /// A creature was hurt by a hazard when entering the field.
    HazardDamage {
        pos: Position,
        hazard: Hazard,
        amount: u16,
        hp: u16,
    },
    ResidualDamage {
        pos: Position,
        status: NonVolatileStatus,
        amount: u16,
        hp: u16,
    },
    WeatherStarted {
        weather: Weather,
    },
    WeatherEnded {
        weather: Weather,
    },
    WeatherDamage {
        pos: Position,
        weather: Weather,
        amount: u16,
        hp: u16,
    },
    /// An item from the bag was used.
    ItemUsed {
        side: SideId,
        item: ContentId,
        /// Party member the item was used on, if any.
        party: Option<u8>,
    },
    PpRestored {
        side: SideId,
        party: u8,
    },
    Revived {
        side: SideId,
        party: u8,
        hp: u16,
    },
    /// A capture attempt; `shakes` before breaking free or being caught.
    CaptureAttempt {
        target: Position,
        shakes: u8,
        caught: bool,
        /// A critical capture (gen 5+).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        critical: bool,
    },
    Fainted {
        pos: Position,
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

/// Why a move cannot be selected or used (concept §8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveBlock {
    Disabled,
    Taunted,
    Tormented,
    /// An opponent on the field imprisons the move.
    Imprisoned,
}
