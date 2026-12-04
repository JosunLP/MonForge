use crate::{BattleEvent, MoveBlock};
use monforge_domain::{
    AbilityEffect, BallBonus, BattleSetting, BattleStat, CatchEffect, ContentId, Creature, Dex,
    Hazard, HeldEffect, MoveCategory, MoveDef, MoveEffect, MoveSlot, MoveTarget, NonVolatileStatus,
    Screen, StatBlock, Type, UseEffect, Vanish, Volatile, Weather,
};
use monforge_rules::{
    CritStages, Effectiveness, Rng, RuleProfile,
    capture::{CaptureInput, attempt_capture},
    damage::{DamageInput, WeatherModifier, calc_damage},
    escape::{Escape, escape},
    evolution::{creature_stats, friendship_on_faint, friendship_on_level_up, gain_friendship},
    experience::{ExpBonus, apply_exp_bonus, exp_for_level, exp_yield},
    stats::{accuracy_stage, apply_stage, hit_threshold_classic},
    typechart::effectiveness,
};
use serde::{Deserialize, Serialize};

/// Index of a battle side: 0 is the player, 1 the opponent.
pub type SideId = u8;
pub const SIDES: [SideId; 2] = [0, 1];

/// A place on the field: side and slot (0 in single battles, 0–1 in
/// double battles).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub struct Position {
    pub side: SideId,
    pub slot: u8,
}

impl Position {
    pub const fn new(side: SideId, slot: u8) -> Self {
        Self { side, slot }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleKind {
    Wild,
    Trainer,
}

/// Battle format (concept §8.2). Triple, rotation, horde and multi battles
/// are tracked in the feature register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleFormat {
    #[default]
    Single,
    Double,
    /// Three creatures per side (Gen 5+); only adjacent creatures can be
    /// targeted.
    Triple,
}

impl BattleFormat {
    pub const fn slots(self) -> usize {
        match self {
            BattleFormat::Single => 1,
            BattleFormat::Double => 2,
            BattleFormat::Triple => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Outcome {
    Won {
        winner: SideId,
    },
    Fled {
        side: SideId,
    },
    /// `side` caught the opposing party member `party`.
    Caught {
        side: SideId,
        party: u8,
    },
}

/// A choice for one creature on the field for one turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    Move {
        slot: u8,
        /// Chosen target for single-target moves; picked automatically
        /// when omitted or no longer valid.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<Position>,
        /// Reserve to send in if the move switches the user out (pivot);
        /// the first reserve when omitted or no longer available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        switch_to: Option<u8>,
    },
    /// Only legal when no move has PP left.
    Struggle,
    Switch {
        party: u8,
    },
    /// Uses an item from the side's bag, optionally on a party member.
    UseItem {
        item: ContentId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        party: Option<u8>,
    },
    Run,
}

impl Action {
    /// A move without an explicit target.
    pub const fn mv(slot: u8) -> Self {
        Action::Move {
            slot,
            target: None,
            switch_to: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("the battle is already over")]
    BattleOver,
    #[error("side {0} must first send in a replacement")]
    ReplacementPending(SideId),
    #[error("no replacement is required at {0:?}")]
    NoReplacementNeeded(Position),
    #[error("exactly one action is required for {0:?}")]
    MissingAction(Position),
    #[error("{0:?} cannot act this turn")]
    UnexpectedAction(Position),
    #[error("move slot {0} does not exist")]
    NoSuchMove(u8),
    #[error("move slot {0} has no PP left")]
    NoPp(u8),
    #[error("the held choice item locks the user into move slot {0}")]
    ChoiceLocked(u8),
    #[error("{0:?} is not a valid target")]
    InvalidTarget(Position),
    #[error("move slot {0} cannot be used: {1:?}")]
    MoveBlocked(u8, MoveBlock),
    #[error("struggle is only possible when no move can be used")]
    StruggleNotAllowed,
    #[error("party member {0} cannot be switched in")]
    InvalidSwitch(u8),
    #[error("fleeing is not possible here")]
    CannotRun,
    #[error("{0:?} is trapped and cannot leave")]
    Trapped(Position),
    #[error("item `{0}` is not in the bag")]
    NoSuchItem(ContentId),
    #[error("item `{0}` cannot be used in battle")]
    ItemNotUsable(ContentId),
    #[error("item `{0}` has no effect on that target")]
    InvalidItemTarget(ContentId),
    #[error("capturing is not possible here")]
    CannotCapture,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BattleError {
    #[error("side {0} has no creature able to battle")]
    EmptyParty(SideId),
    #[error("unknown species `{0}`")]
    UnknownSpecies(ContentId),
    #[error("unknown move `{0}`")]
    UnknownMove(ContentId),
    #[error("a wild battle requires one wild creature per field slot")]
    InvalidWildSide,
    #[error("the rule profile does not support this battle format")]
    UnsupportedFormat,
}

/// A creature taking part in a battle, with battle-only state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combatant {
    pub creature: Creature,
    pub types: Vec<Type>,
    pub stats: StatBlock,
    pub stages: [i8; 7],
    pub sleep_turns: u8,
    pub toxic_counter: u8,
    pub flinched: bool,
    pub participated: bool,
    /// Move slot the user is locked into by a choice item.
    #[serde(default)]
    pub choice_lock: Option<u8>,
    /// Resolved ability building blocks (empty before generation 3).
    #[serde(default)]
    pub ability_effects: Vec<AbilityEffect>,
    /// Resolved held-item effects (empty before generation 2).
    #[serde(default)]
    pub held_effects: Vec<HeldEffect>,
    /// Species base speed (Gen 1 critical hits); 0 in old saves.
    #[serde(default)]
    pub base_speed: u16,
    /// Turns of confusion left (0 = not confused).
    #[serde(default)]
    pub confusion_turns: u8,
    /// The creature this one is infatuated with.
    #[serde(default)]
    pub attracted_to: Option<Position>,
    /// The held item was knocked off: it has no effect for the rest of
    /// the battle but stays with the creature afterwards.
    #[serde(default)]
    pub item_knocked_off: bool,
    /// Held item before the first steal or swap, restored after trainer
    /// battles (concept §8.12).
    #[serde(default)]
    pub original_item: Option<Option<ContentId>>,
    /// Ability set by a move while on the field (`Some(None)` =
    /// suppressed); cleared when the creature leaves.
    #[serde(default)]
    pub battle_ability: Option<Option<ContentId>>,
    /// Effects of the own ability while `battle_ability` is set.
    #[serde(default)]
    pub own_ability_effects: Option<Vec<AbilityEffect>>,
    /// Move slot used last (`None` after struggling or a switch).
    #[serde(default)]
    pub last_move: Option<u8>,
    /// Disabled move slot and the turns left.
    #[serde(default)]
    pub disabled: Option<(u8, u8)>,
    /// Turns of taunt left and the status move slots it blocks.
    #[serde(default)]
    pub taunt: Option<(u8, Vec<u8>)>,
    /// The same move cannot be used twice in a row.
    #[serde(default)]
    pub tormented: bool,
    /// Loses 1/4 of its max HP at the end of every turn.
    #[serde(default)]
    pub cursed: bool,
    /// Opponents cannot use moves this creature knows.
    #[serde(default)]
    pub imprisoning: bool,
    /// Rooted: heals each turn, cannot switch, flee or be forced out.
    #[serde(default)]
    pub rooted: bool,
    /// A two-turn move is charged: move slot and chosen target of the
    /// strike next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charging: Option<(u8, Option<Position>)>,
    /// Out of reach while charging (fly-, dig-, dive-like).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vanished: Option<Vanish>,
    /// Focus energy is active: higher critical-hit chance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focused: bool,
    /// A pivot move hit this action; the user switches out after it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pivot_ready: bool,
    /// Cannot switch or flee while the creature at this position stays.
    #[serde(default)]
    pub held_by: Option<Position>,
    /// Position whose creature is healed by this creature's seed.
    #[serde(default)]
    pub seeded_by: Option<Position>,
    /// Trapped by the creature at a position for the given turns.
    #[serde(default)]
    pub trapped: Option<(Position, u8)>,
}

fn held_effects(profile: &RuleProfile, dex: &dyn Dex, item: Option<&ContentId>) -> Vec<HeldEffect> {
    match item {
        Some(id) if profile.has_held_items() => {
            dex.item(id).map(|i| i.held.clone()).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

impl Combatant {
    fn new(profile: &RuleProfile, dex: &dyn Dex, creature: Creature) -> Result<Self, BattleError> {
        let def = dex
            .species(&creature.species)
            .ok_or_else(|| BattleError::UnknownSpecies(creature.species.clone()))?;
        for slot in &creature.moves {
            if dex.move_def(&slot.id).is_none() {
                return Err(BattleError::UnknownMove(slot.id.clone()));
            }
        }
        let stats = creature_stats(profile, dex, &creature).unwrap_or_default();
        let ability_effects = match &creature.ability {
            Some(id) if profile.has_abilities() => dex
                .ability(id)
                .map(|a| a.effects.clone())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let held_effects = held_effects(profile, dex, creature.held_item.as_ref());
        let mut creature = creature;
        creature.current_hp = creature.current_hp.min(stats.hp);
        Ok(Self {
            types: def.types.clone(),
            stats,
            stages: [0; 7],
            sleep_turns: if creature.status == Some(NonVolatileStatus::Sleep) {
                2
            } else {
                0
            },
            toxic_counter: 0,
            flinched: false,
            participated: false,
            choice_lock: None,
            ability_effects,
            held_effects,
            base_speed: def.base_stats.speed,
            confusion_turns: 0,
            attracted_to: None,
            last_move: None,
            disabled: None,
            taunt: None,
            tormented: false,
            cursed: false,
            imprisoning: false,
            rooted: false,
            focused: false,
            charging: None,
            vanished: None,
            pivot_ready: false,
            held_by: None,
            item_knocked_off: false,
            original_item: None,
            battle_ability: None,
            own_ability_effects: None,
            seeded_by: None,
            trapped: None,
            creature,
        })
    }

    /// The held item that currently works in battle.
    pub fn active_item(&self) -> Option<&ContentId> {
        self.creature
            .held_item
            .as_ref()
            .filter(|_| !self.item_knocked_off)
    }

    /// The ability that currently works (after suppression or swaps).
    pub fn current_ability(&self) -> Option<&ContentId> {
        match &self.battle_ability {
            Some(a) => a.as_ref(),
            None => self.creature.ability.as_ref(),
        }
    }

    /// Replaces the ability until the creature leaves the field.
    fn set_ability(&mut self, ability: Option<ContentId>, effects: Vec<AbilityEffect>) {
        if self.own_ability_effects.is_none() {
            self.own_ability_effects = Some(std::mem::take(&mut self.ability_effects));
        }
        self.battle_ability = Some(ability);
        self.ability_effects = effects;
    }

    /// Gives the creature a new held item during battle.
    fn set_item(&mut self, profile: &RuleProfile, dex: &dyn Dex, item: Option<ContentId>) {
        if self.original_item.is_none() {
            self.original_item = Some(self.creature.held_item.clone());
        }
        self.held_effects = held_effects(profile, dex, item.as_ref());
        self.choice_lock = None;
        self.creature.held_item = item;
    }

    pub fn hp(&self) -> u16 {
        self.creature.current_hp
    }
    pub fn max_hp(&self) -> u16 {
        self.stats.hp
    }
    pub fn is_fainted(&self) -> bool {
        self.creature.current_hp == 0
    }
    pub fn stage(&self, stat: BattleStat) -> i8 {
        self.stages[stat.index()]
    }

    fn ability(&self, pred: impl Fn(&AbilityEffect) -> bool) -> bool {
        self.ability_effects.iter().any(pred)
    }

    /// The ability prevents the temporary condition.
    fn immune_to(&self, volatile: Volatile) -> bool {
        self.ability(
            |a| matches!(a, AbilityEffect::VolatileImmunity { volatile: v } if *v == volatile),
        )
    }

    fn held(&self, pred: impl Fn(&HeldEffect) -> bool) -> bool {
        self.held_effects.iter().any(pred)
    }

    fn choice_stat(&self) -> Option<BattleStat> {
        self.held_effects.iter().find_map(|h| match h {
            HeldEffect::Choice { stat } => Some(*stat),
            _ => None,
        })
    }

    /// Why move `slot` cannot be used right now, if it cannot.
    pub fn move_block(&self, slot: u8) -> Option<MoveBlock> {
        if self.disabled.is_some_and(|(s, _)| s == slot) {
            Some(MoveBlock::Disabled)
        } else if self.taunt.as_ref().is_some_and(|(_, s)| s.contains(&slot)) {
            Some(MoveBlock::Taunted)
        } else if self.tormented && self.last_move == Some(slot) {
            Some(MoveBlock::Tormented)
        } else {
            None
        }
    }

    /// Move slots that can be chosen (PP left, not locked or blocked).
    pub fn usable_slots(&self) -> Vec<u8> {
        (0..self.creature.moves.len() as u8)
            .filter(|&i| {
                self.creature.moves[usize::from(i)].pp > 0
                    && self.choice_lock.is_none_or(|l| l == i)
                    && self.move_block(i).is_none()
            })
            .collect()
    }

    /// Removes a consumed held item.
    fn consume_item(&mut self) -> Option<ContentId> {
        self.held_effects.clear();
        self.creature.held_item.take()
    }

    fn reset_volatile(&mut self) {
        self.stages = [0; 7];
        self.flinched = false;
        self.choice_lock = None;
        self.confusion_turns = 0;
        self.attracted_to = None;
        if let Some(own) = self.own_ability_effects.take() {
            self.ability_effects = own;
        }
        self.battle_ability = None;
        self.seeded_by = None;
        self.trapped = None;
        self.last_move = None;
        self.disabled = None;
        self.taunt = None;
        self.tormented = false;
        self.cursed = false;
        self.imprisoning = false;
        self.rooted = false;
        self.focused = false;
        self.charging = None;
        self.vanished = None;
        self.held_by = None;
        if self.creature.status == Some(NonVolatileStatus::BadPoison) {
            self.toxic_counter = 1;
        }
    }

    fn effective_speed(&self, weather: Option<Weather>) -> u32 {
        let mut s = apply_stage(u32::from(self.stats.speed), self.stage(BattleStat::Speed));
        if self.choice_stat() == Some(BattleStat::Speed) {
            s = s * 3 / 2;
        }
        if let Some(w) = weather
            && self
                .ability(|a| matches!(a, AbilityEffect::WeatherSpeed { weather } if *weather == w))
        {
            s *= 2;
        }
        if self.creature.status == Some(NonVolatileStatus::Paralysis) {
            s /= 4;
        }
        s
    }

    fn damage(&mut self, amount: u32) -> u16 {
        let amount = amount.min(u32::from(self.creature.current_hp)) as u16;
        self.creature.current_hp -= amount;
        amount
    }

    fn heal(&mut self, amount: u32) -> u16 {
        let missing = self.max_hp() - self.creature.current_hp;
        let amount = amount.min(u32::from(missing)) as u16;
        self.creature.current_hp += amount;
        amount
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    pub name: String,
    pub party: Vec<Combatant>,
    /// Party index per field slot.
    pub active: Vec<usize>,
    /// Field slots waiting for a replacement after a faint.
    pub pending: Vec<bool>,
    pub gains_experience: bool,
    /// Bag contents usable in this battle: `(item, count)`.
    #[serde(default)]
    pub bag: Vec<(ContentId, u16)>,
    /// Screens on this side (concept §8.4).
    #[serde(default)]
    pub screens: Vec<ActiveScreen>,
    /// Entry hazards on this side with their layers.
    #[serde(default)]
    pub hazards: Vec<(Hazard, u8)>,
    /// The trainer's id: creatures from another id count as traded for
    /// experience. `None`: no trade bonus.
    #[serde(default)]
    pub trainer_id: Option<u32>,
}

/// A screen on one side of the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveScreen {
    pub screen: Screen,
    /// Turns left; `None` lasts until `owner` leaves the field (Gen 1).
    pub turns: Option<u8>,
    /// Field slot of the creature that set it.
    pub owner: u8,
}

impl Side {
    /// Layers of a hazard on this side.
    pub fn hazard(&self, hazard: Hazard) -> u8 {
        self.hazards
            .iter()
            .find(|(h, _)| *h == hazard)
            .map_or(0, |(_, n)| *n)
    }

    pub fn has_screen(&self, screen: Screen) -> bool {
        self.screens.iter().any(|s| s.screen == screen)
    }

    /// The creature in slot 0.
    pub fn active(&self) -> &Combatant {
        &self.party[self.active[0]]
    }
    pub fn at(&self, slot: u8) -> &Combatant {
        &self.party[self.active[usize::from(slot)]]
    }
    fn at_mut(&mut self, slot: u8) -> &mut Combatant {
        let i = self.active[usize::from(slot)];
        &mut self.party[i]
    }
    fn is_active(&self, party: usize) -> bool {
        self.active.contains(&party)
    }
    /// Healthy party members that are not on the field.
    pub fn reserves(&self) -> Vec<usize> {
        (0..self.party.len())
            .filter(|i| !self.is_active(*i) && !self.party[*i].is_fainted())
            .collect()
    }
    pub fn has_reserves(&self) -> bool {
        !self.reserves().is_empty()
    }
    fn all_fainted(&self) -> bool {
        self.party.iter().all(Combatant::is_fainted)
    }
    fn bag_count(&self, item: &ContentId) -> u16 {
        self.bag
            .iter()
            .find(|(i, _)| i == item)
            .map_or(0, |(_, n)| *n)
    }
    fn take_item(&mut self, item: &ContentId) {
        if let Some(entry) = self.bag.iter_mut().find(|(i, _)| i == item) {
            entry.1 = entry.1.saturating_sub(1);
        }
        self.bag.retain(|(_, n)| *n > 0);
    }
}

/// A serialisable battle. Store it in save data to resume offline battles
/// exactly (concept §13.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub profile: RuleProfile,
    pub kind: BattleKind,
    #[serde(default)]
    pub format: BattleFormat,
    pub sides: [Side; 2],
    pub turn: u32,
    pub outcome: Option<Outcome>,
    /// Current weather and remaining turns (`None` = until replaced).
    #[serde(default)]
    pub weather: Option<(Weather, Option<u8>)>,
    /// Species the player has caught; raises the chance of critical
    /// captures from gen 5 on. Set by the caller after creation.
    #[serde(default)]
    pub caught_species: u16,
    /// Where and when the battle takes place (ball bonuses). Set by the
    /// caller after creation.
    #[serde(default)]
    pub settings: Vec<BattleSetting>,
    /// Species of the opponents the player has already caught (ball
    /// bonuses). Set by the caller after creation.
    #[serde(default)]
    pub caught_before: Vec<ContentId>,
    rng: Rng,
    escape_attempts: u32,
    /// Positions that already acted this turn.
    acted: Vec<Position>,
    /// Positions that chose to switch out this turn and have not yet
    /// done so (pursuit-like moves).
    #[serde(default)]
    switching: Vec<Position>,
}

/// Damage-dealing move context for one target.
struct Hit<'a> {
    user: Position,
    target: Position,
    mv: &'a MoveDef,
    typeless: bool,
    spread: bool,
}

impl Battle {
    /// Creates a single battle. See [`Battle::with_format`].
    pub fn new(
        profile: RuleProfile,
        dex: &dyn Dex,
        kind: BattleKind,
        sides: [(String, Vec<Creature>); 2],
        seed: u64,
    ) -> Result<(Self, Vec<BattleEvent>), BattleError> {
        Self::with_format(profile, dex, kind, BattleFormat::Single, sides, seed)
    }

    /// Creates a battle and returns the initial switch-in events. Side 0
    /// is the player and receives experience.
    pub fn with_format(
        profile: RuleProfile,
        dex: &dyn Dex,
        kind: BattleKind,
        format: BattleFormat,
        sides: [(String, Vec<Creature>); 2],
        seed: u64,
    ) -> Result<(Self, Vec<BattleEvent>), BattleError> {
        Self::with_field_weather(profile, dex, kind, format, sides, seed, None)
    }

    /// Like [`Battle::with_format`], starting in the overworld weather of
    /// the place (Gen 3+, lasting until replaced; concept §8.4). Entry
    /// abilities resolve afterwards and may replace it.
    pub fn with_field_weather(
        profile: RuleProfile,
        dex: &dyn Dex,
        kind: BattleKind,
        format: BattleFormat,
        sides: [(String, Vec<Creature>); 2],
        seed: u64,
        weather: Option<Weather>,
    ) -> Result<(Self, Vec<BattleEvent>), BattleError> {
        let supported = match format {
            BattleFormat::Single => true,
            BattleFormat::Double => profile.has_double_battles(),
            BattleFormat::Triple => profile.has_triple_battles(),
        };
        if !supported {
            return Err(BattleError::UnsupportedFormat);
        }
        let slots = format.slots();
        let [(n0, p0), (n1, p1)] = sides;
        if kind == BattleKind::Wild && (p1.is_empty() || p1.len() > slots) {
            return Err(BattleError::InvalidWildSide);
        }
        let build = |id: SideId, name: String, party: Vec<Creature>| -> Result<Side, BattleError> {
            let party = party
                .into_iter()
                .map(|c| Combatant::new(&profile, dex, c))
                .collect::<Result<Vec<_>, _>>()?;
            let healthy: Vec<usize> = (0..party.len())
                .filter(|i| !party[*i].is_fainted())
                .collect();
            if healthy.is_empty() {
                return Err(BattleError::EmptyParty(id));
            }
            // Fill every slot; with too few healthy creatures a slot keeps
            // a fainted creature and stays empty.
            let mut active: Vec<usize> = healthy.iter().copied().take(slots).collect();
            let filler: Vec<usize> = (0..party.len())
                .filter(|i| party[*i].is_fainted())
                .take(slots - active.len())
                .collect();
            active.extend(filler);
            let n = active.len();
            Ok(Side {
                name,
                party,
                active,
                pending: vec![false; n],
                gains_experience: id == 0,
                bag: Vec::new(),
                screens: Vec::new(),
                hazards: Vec::new(),
                trainer_id: None,
            })
        };
        let sides = [build(0, n0, p0)?, build(1, n1, p1)?];
        let mut battle = Battle {
            profile,
            kind,
            format,
            sides,
            turn: 0,
            outcome: None,
            weather: None,
            caught_species: 0,
            settings: Vec::new(),
            caught_before: Vec::new(),
            rng: Rng::from_seed(seed),
            escape_attempts: 0,
            acted: Vec::new(),
            switching: Vec::new(),
        };
        let mut events = Vec::new();
        if let Some(weather) = weather
            && battle.profile.gen_no() >= 3
        {
            battle.set_weather(weather, None, &mut events);
        }
        for pos in battle.positions() {
            if !battle.combatant(pos).is_fainted() {
                battle.announce_switch(pos, &mut events);
            }
        }
        // Entry abilities resolve after everyone is on the field, fastest first.
        for pos in battle.by_speed(battle.live_positions()) {
            battle.on_entry(pos, &mut events);
        }
        Ok((battle, events))
    }

    /// Sets the trainer id of a side (trade experience bonus).
    pub fn set_trainer_id(&mut self, side: SideId, id: u32) {
        self.sides[side as usize].trainer_id = Some(id);
    }

    /// Gives a side a bag of items usable during the battle.
    pub fn set_bag(&mut self, side: SideId, bag: Vec<(ContentId, u16)>) {
        self.sides[side as usize].bag = bag.into_iter().filter(|(_, n)| *n > 0).collect();
    }

    pub fn side(&self, side: SideId) -> &Side {
        &self.sides[side as usize]
    }

    /// The creature in slot 0 of a side.
    pub fn active(&self, side: SideId) -> &Combatant {
        self.side(side).active()
    }

    pub fn combatant(&self, pos: Position) -> &Combatant {
        self.side(pos.side).at(pos.slot)
    }

    fn combatant_mut(&mut self, pos: Position) -> &mut Combatant {
        self.sides[pos.side as usize].at_mut(pos.slot)
    }

    /// Every field slot of both sides.
    pub fn positions(&self) -> Vec<Position> {
        SIDES
            .iter()
            .flat_map(|s| {
                (0..self.side(*s).active.len()).map(move |slot| Position::new(*s, slot as u8))
            })
            .collect()
    }

    /// Field slots holding a creature that can still act.
    pub fn live_positions(&self) -> Vec<Position> {
        self.positions()
            .into_iter()
            .filter(|p| !self.combatant(*p).is_fainted())
            .collect()
    }

    /// Live positions of one side, i.e. those that need an action.
    pub fn live_slots(&self, side: SideId) -> Vec<Position> {
        self.live_positions()
            .into_iter()
            .filter(|p| p.side == side)
            .collect()
    }

    fn ally(&self, pos: Position) -> Option<Position> {
        (0..self.side(pos.side).active.len() as u8)
            .map(|slot| Position::new(pos.side, slot))
            .find(|p| *p != pos && self.adjacent(pos, *p))
    }

    /// Column of a position on the field: slot `i` of one side faces
    /// slot `i` of the other.
    fn column(&self, pos: Position) -> i8 {
        pos.slot as i8
    }

    /// Whether two positions are adjacent (concept §8.2). In singles and
    /// doubles everything is adjacent; in triples the outer creatures do
    /// not reach the far outer creature of the other side.
    pub fn adjacent(&self, a: Position, b: Position) -> bool {
        if a.side == b.side {
            (i16::from(a.slot) - i16::from(b.slot)).abs() <= 1
        } else {
            (self.column(a) - self.column(b)).abs() <= 1
        }
    }

    /// Live opponents a creature can reach with an adjacent move.
    pub fn adjacent_opponents(&self, pos: Position) -> Vec<Position> {
        self.live_slots(1 - pos.side)
            .into_iter()
            .filter(|p| self.adjacent(pos, *p))
            .collect()
    }

    fn opponents(&self, pos: Position) -> Vec<Position> {
        self.live_slots(1 - pos.side)
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn needs_replacement(&self, side: SideId) -> bool {
        self.side(side).pending.iter().any(|p| *p)
    }

    /// Slots of a side waiting for a replacement.
    pub fn pending_replacements(&self, side: SideId) -> Vec<Position> {
        self.side(side)
            .pending
            .iter()
            .enumerate()
            .filter(|(_, p)| **p)
            .map(|(slot, _)| Position::new(side, slot as u8))
            .collect()
    }

    /// Returns the parties with their updated HP, PP, status and experience.
    /// The parties after the battle. Knocked-off items stay with their
    /// holders; stolen or swapped items return to their owners after
    /// trainer battles and stay where they are after wild battles.
    pub fn into_parties(self) -> [Vec<Creature>; 2] {
        let restore = self.kind == BattleKind::Trainer;
        self.sides.map(|s| {
            s.party
                .into_iter()
                .map(|c| {
                    let mut creature = c.creature;
                    if restore && let Some(item) = c.original_item {
                        creature.held_item = item;
                    }
                    creature
                })
                .collect()
        })
    }

    /// All currently legal actions for a field position (without item
    /// actions, which depend on content and target).
    /// The action `pos` must take this turn, if any: the strike of a
    /// charged two-turn move. [`Battle::play_turn_with`] fills it in for
    /// the position, whatever was chosen.
    pub fn forced_action(&self, pos: Position) -> Option<Action> {
        if usize::from(pos.slot) >= self.side(pos.side).active.len()
            || self.combatant(pos).is_fainted()
        {
            return None;
        }
        let (slot, target) = self.combatant(pos).charging?;
        Some(Action::Move {
            slot,
            target,
            switch_to: None,
        })
    }

    pub fn legal_actions(&self, pos: Position) -> Vec<Action> {
        if self.is_over()
            || self.needs_replacement(pos.side)
            || usize::from(pos.slot) >= self.side(pos.side).active.len()
            || self.combatant(pos).is_fainted()
        {
            return Vec::new();
        }
        if let Some(forced) = self.forced_action(pos) {
            return vec![forced];
        }
        let mut out: Vec<Action> = self.usable_slots(pos).into_iter().map(Action::mv).collect();
        if out.is_empty() {
            out.push(Action::Struggle);
        }
        if self.may_switch(pos) {
            for i in self.side(pos.side).reserves() {
                out.push(Action::Switch { party: i as u8 });
            }
        }
        if self.can_run(pos.side) && self.may_flee(pos) {
            out.push(Action::Run);
        }
        out
    }

    /// `pos` cannot switch out: held by a trapping move or an opponent's
    /// trapping ability (ghosts escape from Gen 6).
    pub fn is_trapped(&self, pos: Position) -> bool {
        let c = self.combatant(pos);
        // Self-imposed: ghosts stay rooted, too.
        if c.rooted {
            return true;
        }
        if self.profile.ghosts_escape_traps() && c.types.contains(&Type::Ghost) {
            return false;
        }
        c.trapped.is_some()
            || c.held_by.is_some()
            || self
                .opponents(pos)
                .into_iter()
                .filter(|&o| self.adjacent(o, pos))
                .any(|o| {
                    self.combatant(o).ability(|a| match a {
                        AbilityEffect::TrapOpponents {
                            only_types,
                            except_types,
                        } => {
                            (only_types.is_empty()
                                || c.types.iter().any(|t| only_types.contains(t)))
                                && !c.types.iter().any(|t| except_types.contains(t))
                        }
                        _ => false,
                    })
                })
    }

    /// `pos` may switch out: not trapped, or holding a free-switch item.
    fn may_switch(&self, pos: Position) -> bool {
        !self.is_trapped(pos)
            || self
                .combatant(pos)
                .held(|h| matches!(h, HeldEffect::FreeSwitch))
    }

    /// `pos` has an escape ability or held item.
    fn has_escape(&self, pos: Position) -> bool {
        let c = self.combatant(pos);
        c.ability(|a| matches!(a, AbilityEffect::Escape))
            || c.held(|h| matches!(h, HeldEffect::Escape))
    }

    /// `pos` may try to flee: not trapped, or an escape effect works
    /// despite the trap (Gen 4+).
    fn may_flee(&self, pos: Position) -> bool {
        !self.is_trapped(pos) || (self.has_escape(pos) && self.profile.escape_ignores_traps())
    }

    /// Why move `slot` of `pos` cannot be used right now: the creature's
    /// own blocks or an imprisoning opponent that knows the move.
    pub fn move_block(&self, pos: Position, slot: u8) -> Option<MoveBlock> {
        let c = self.combatant(pos);
        if let Some(reason) = c.move_block(slot) {
            return Some(reason);
        }
        let id = &c.creature.moves.get(usize::from(slot))?.id;
        self.opponents(pos)
            .into_iter()
            .map(|o| self.combatant(o))
            .any(|o| o.imprisoning && o.creature.moves.iter().any(|m| &m.id == id))
            .then_some(MoveBlock::Imprisoned)
    }

    /// Move slots `pos` can choose (PP left, not locked or blocked).
    pub fn usable_slots(&self, pos: Position) -> Vec<u8> {
        self.combatant(pos)
            .usable_slots()
            .into_iter()
            .filter(|&s| self.move_block(pos, s).is_none())
            .collect()
    }

    fn can_run(&self, side: SideId) -> bool {
        self.kind == BattleKind::Wild && side == 0
    }

    /// Validates one action of one position.
    pub fn validate(
        &self,
        dex: &dyn Dex,
        pos: Position,
        action: &Action,
    ) -> Result<(), ActionError> {
        if self.is_over() {
            return Err(ActionError::BattleOver);
        }
        if self.needs_replacement(pos.side) {
            return Err(ActionError::ReplacementPending(pos.side));
        }
        if usize::from(pos.slot) >= self.side(pos.side).active.len()
            || self.combatant(pos).is_fainted()
        {
            return Err(ActionError::UnexpectedAction(pos));
        }
        let c = self.combatant(pos);
        let moves = &c.creature.moves;
        match action {
            Action::Move {
                slot,
                target,
                switch_to,
            } => {
                if let Some(party) = switch_to
                    && !self
                        .side(pos.side)
                        .reserves()
                        .contains(&usize::from(*party))
                {
                    return Err(ActionError::InvalidSwitch(*party));
                }
                match moves.get(usize::from(*slot)) {
                    None => return Err(ActionError::NoSuchMove(*slot)),
                    Some(m) if m.pp == 0 => return Err(ActionError::NoPp(*slot)),
                    Some(_) => {}
                }
                if let Some(lock) = c.choice_lock
                    && lock != *slot
                    && moves.get(usize::from(lock)).is_some_and(|m| m.pp > 0)
                {
                    return Err(ActionError::ChoiceLocked(lock));
                }
                if let Some(reason) = self.move_block(pos, *slot) {
                    return Err(ActionError::MoveBlocked(*slot, reason));
                }
                if let Some(t) = target
                    && (*t == pos
                        || t.side > 1
                        || usize::from(t.slot) >= self.side(t.side).active.len()
                        || !self.adjacent(pos, *t))
                {
                    return Err(ActionError::InvalidTarget(*t));
                }
                Ok(())
            }
            Action::Struggle => {
                if !self.usable_slots(pos).is_empty() {
                    Err(ActionError::StruggleNotAllowed)
                } else {
                    Ok(())
                }
            }
            Action::Switch { .. } if !self.may_switch(pos) => Err(ActionError::Trapped(pos)),
            Action::Run if self.can_run(pos.side) && !self.may_flee(pos) => {
                Err(ActionError::Trapped(pos))
            }
            Action::Switch { party } => self.validate_switch(pos.side, *party),
            Action::UseItem { item, party } => self.validate_item(dex, pos, item, *party),
            Action::Run => {
                if self.can_run(pos.side) {
                    Ok(())
                } else {
                    Err(ActionError::CannotRun)
                }
            }
        }
    }

    fn validate_switch(&self, side: SideId, party: u8) -> Result<(), ActionError> {
        if self.side(side).reserves().contains(&usize::from(party)) {
            Ok(())
        } else {
            Err(ActionError::InvalidSwitch(party))
        }
    }

    fn validate_item(
        &self,
        dex: &dyn Dex,
        pos: Position,
        item: &ContentId,
        party: Option<u8>,
    ) -> Result<(), ActionError> {
        let s = self.side(pos.side);
        if s.bag_count(item) == 0 {
            return Err(ActionError::NoSuchItem(item.clone()));
        }
        let def = dex
            .item(item)
            .ok_or_else(|| ActionError::NoSuchItem(item.clone()))?;
        let Some(effect) = def.use_effect.as_ref().filter(|_| def.usable_in_battle) else {
            return Err(ActionError::ItemNotUsable(item.clone()));
        };
        let bad = || Err(ActionError::InvalidItemTarget(item.clone()));
        let member = || party.and_then(|p| s.party.get(usize::from(p)));
        match effect {
            UseEffect::Ball { .. } => {
                if self.kind != BattleKind::Wild || pos.side != 0 || self.opponents(pos).len() != 1
                {
                    return Err(ActionError::CannotCapture);
                }
                Ok(())
            }
            UseEffect::StatBoost { .. } | UseEffect::Focus => Ok(()),
            UseEffect::HealHp { .. } => match member() {
                Some(c) if !c.is_fainted() && c.hp() < c.max_hp() => Ok(()),
                _ => bad(),
            },
            UseEffect::CureStatus { status } => match member() {
                Some(c)
                    if !c.is_fainted()
                        && c.creature.status.is_some()
                        && status.is_none_or(|st| c.creature.status == Some(st)) =>
                {
                    Ok(())
                }
                _ => bad(),
            },
            UseEffect::Revive { .. } => match party {
                Some(p)
                    if member().is_some_and(Combatant::is_fainted)
                        && !s.is_active(usize::from(p)) =>
                {
                    Ok(())
                }
                _ => bad(),
            },
            UseEffect::RestorePp { .. } => match member() {
                Some(c) if c.creature.moves.iter().any(|m| m.pp < m.max_pp) => Ok(()),
                _ => bad(),
            },
            UseEffect::Evolve
            | UseEffect::Fish { .. }
            | UseEffect::Repel { .. }
            | UseEffect::Bike
            | UseEffect::Treat
            | UseEffect::TeachMove { .. } => Err(ActionError::ItemNotUsable(item.clone())),
        }
    }

    /// Sends in a replacement after the creature at `pos` fainted.
    pub fn replace(&mut self, pos: Position, party: u8) -> Result<Vec<BattleEvent>, ActionError> {
        if self.is_over() {
            return Err(ActionError::BattleOver);
        }
        if !self
            .side(pos.side)
            .pending
            .get(usize::from(pos.slot))
            .copied()
            .unwrap_or(false)
        {
            return Err(ActionError::NoReplacementNeeded(pos));
        }
        self.validate_switch(pos.side, party)?;
        let mut events = Vec::new();
        self.sides[pos.side as usize].pending[usize::from(pos.slot)] = false;
        self.switch_in(pos, usize::from(party), &mut events);
        self.on_entry(pos, &mut events);
        // Hazards may knock out the replacement (no experience is awarded).
        self.check_faint_opt(None, pos, &mut events);
        Ok(events)
    }

    /// Resolves one turn of a single battle.
    pub fn play_turn(
        &mut self,
        dex: &dyn Dex,
        actions: [Action; 2],
    ) -> Result<Vec<BattleEvent>, ActionError> {
        let [a, b] = actions;
        self.play_turn_with(
            dex,
            vec![(Position::new(0, 0), a), (Position::new(1, 0), b)],
        )
    }

    /// Resolves one full turn. `choices` must contain exactly one action
    /// for every live position (see [`Battle::live_positions`]).
    pub fn play_turn_with(
        &mut self,
        dex: &dyn Dex,
        choices: Vec<(Position, Action)>,
    ) -> Result<Vec<BattleEvent>, ActionError> {
        if self.is_over() {
            return Err(ActionError::BattleOver);
        }
        let live = self.live_positions();
        let mut choices = choices;
        let mut forced = Vec::new();
        for pos in &live {
            if let Some(action) = self.forced_action(*pos) {
                choices.retain(|(p, _)| p != pos);
                choices.push((*pos, action));
                forced.push(*pos);
            }
        }
        for (pos, _) in &choices {
            if !live.contains(pos) {
                return Err(ActionError::UnexpectedAction(*pos));
            }
        }
        for pos in &live {
            if choices.iter().filter(|(p, _)| p == pos).count() != 1 {
                return Err(ActionError::MissingAction(*pos));
            }
        }
        for (pos, action) in &choices {
            if !forced.contains(pos) {
                self.validate(dex, *pos, action)?;
            }
        }
        // Cross-position checks: no two switches to the same creature and
        // no more items used than the bag holds.
        for side in SIDES {
            let mine = || choices.iter().filter(move |(p, _)| p.side == side);
            let mut switched = Vec::new();
            for (_, a) in mine() {
                if let Action::Switch { party } = a {
                    if switched.contains(party) {
                        return Err(ActionError::InvalidSwitch(*party));
                    }
                    switched.push(*party);
                }
                if let Action::UseItem { item, .. } = a {
                    let used = mine()
                        .filter(|(_, b)| matches!(b, Action::UseItem { item: i, .. } if i == item))
                        .count();
                    if used > usize::from(self.side(side).bag_count(item)) {
                        return Err(ActionError::NoSuchItem(item.clone()));
                    }
                }
            }
        }

        self.turn += 1;
        self.acted.clear();
        let mut events = vec![BattleEvent::TurnStarted { turn: self.turn }];

        for (pos, action) in self.order(dex, choices) {
            if self.is_over() {
                break;
            }
            if self.combatant(pos).is_fainted() && !matches!(action, Action::Run) {
                continue;
            }
            self.acted.push(pos);
            match action {
                Action::Run => self.try_run(pos, &mut events),
                Action::Switch { party } => {
                    self.switching.retain(|p| *p != pos);
                    // The chosen creature may have been revived/used meanwhile.
                    if self.side(pos.side).reserves().contains(&usize::from(party)) {
                        self.switch_in(pos, usize::from(party), &mut events);
                        self.on_entry(pos, &mut events);
                        self.check_faint(dex, pos, &mut events);
                    }
                }
                Action::Move {
                    slot,
                    target,
                    switch_to,
                } => {
                    self.use_move(dex, pos, Some(slot), target, &mut events);
                    self.pivot(dex, pos, switch_to, &mut events);
                }
                Action::Struggle => self.use_move(dex, pos, None, None, &mut events),
                Action::UseItem { item, party } => {
                    self.use_item(dex, pos, &item, party, &mut events);
                }
            }
        }
        self.switching.clear();
        if !self.is_over() {
            self.end_of_turn(dex, &mut events);
        }
        if !self.is_over() {
            self.shift_to_center(&mut events);
        }
        Ok(events)
    }

    /// Triple battles: when each side has one creature left and they
    /// cannot reach each other, both move to the center (concept §8.2).
    fn shift_to_center(&mut self, events: &mut Vec<BattleEvent>) {
        if self.format != BattleFormat::Triple || SIDES.iter().any(|s| self.needs_replacement(*s)) {
            return;
        }
        let (mine, theirs) = (self.live_slots(0), self.live_slots(1));
        let ([a], [b]) = (mine.as_slice(), theirs.as_slice()) else {
            return;
        };
        if self.adjacent(*a, *b) {
            return;
        }
        for from in [*a, *b] {
            let to = Position::new(from.side, 1);
            if from == to {
                continue;
            }
            let side = &mut self.sides[usize::from(from.side)];
            side.active.swap(usize::from(from.slot), 1);
            side.pending.swap(usize::from(from.slot), 1);
            let swap = |p: &mut Position| {
                if *p == from {
                    *p = to;
                } else if *p == to {
                    *p = from;
                }
            };
            for s in &mut self.sides {
                for c in &mut s.party {
                    for p in [&mut c.attracted_to, &mut c.held_by, &mut c.seeded_by]
                        .into_iter()
                        .flatten()
                    {
                        swap(p);
                    }
                    if let Some((p, _)) = c.trapped.as_mut() {
                        swap(p);
                    }
                    if let Some((_, Some(t))) = c.charging.as_mut() {
                        swap(t);
                    }
                }
            }
            events.push(BattleEvent::ShiftedToCenter { from, to });
        }
    }

    // ----------------------------------------------------------------
    // Turn order
    // ----------------------------------------------------------------

    fn speed_of(&self, pos: Position) -> u32 {
        let tailwind = if self.side(pos.side).has_screen(Screen::Tailwind) {
            2
        } else {
            1
        };
        tailwind
            * self
                .combatant(pos)
                .effective_speed(self.weather.map(|(w, _)| w))
    }

    /// Sorts positions by speed, fastest first; ties are broken randomly.
    fn by_speed(&mut self, positions: Vec<Position>) -> Vec<Position> {
        let keyed = positions
            .into_iter()
            .map(|p| ((0, 0, self.speed_of(p)), p))
            .collect();
        self.sort_keyed(keyed)
    }

    fn sort_keyed<T>(&mut self, mut keyed: Vec<((i32, i32, u32), T)>) -> Vec<T> {
        keyed.sort_by_key(|k| std::cmp::Reverse(k.0));
        let mut i = 0;
        while i < keyed.len() {
            let mut j = i + 1;
            while j < keyed.len() && keyed[j].0 == keyed[i].0 {
                j += 1;
            }
            // Fisher–Yates shuffle of the tie run [i, j).
            for k in (i + 1..j).rev() {
                let r = i + self.rng.below((k - i + 1) as u32) as usize;
                keyed.swap(k, r);
            }
            i = j;
        }
        keyed.into_iter().map(|(_, t)| t).collect()
    }

    fn order(
        &mut self,
        dex: &dyn Dex,
        choices: Vec<(Position, Action)>,
    ) -> Vec<(Position, Action)> {
        self.switching = choices
            .iter()
            .filter(|(_, a)| matches!(a, Action::Switch { .. }))
            .map(|(pos, _)| *pos)
            .collect();
        let keyed = choices
            .into_iter()
            .map(|(pos, action)| {
                let speed = self.speed_of(pos);
                let key = match &action {
                    Action::Run => (4, 0, speed),
                    Action::Switch { .. } | Action::UseItem { .. } => (3, 0, speed),
                    Action::Struggle => (0, 0, speed),
                    Action::Move { slot, target, .. } => {
                        let def = self
                            .combatant(pos)
                            .creature
                            .moves
                            .get(usize::from(*slot))
                            .and_then(|m| dex.move_def(&m.id));
                        let prio = def.map_or(0, |m| i32::from(m.priority));
                        let pursues = def.is_some_and(|m| {
                            self.profile.has_pursuit()
                                && m.effects.contains(&MoveEffect::Pursuit)
                                && self
                                    .resolve_targets(pos, m, *target)
                                    .first()
                                    .is_some_and(|t| self.switching.contains(t))
                        });
                        if pursues {
                            // Ahead of every switch this turn.
                            (3, 1, speed)
                        } else {
                            (0, prio, speed)
                        }
                    }
                };
                (key, (pos, action))
            })
            .collect();
        self.sort_keyed(keyed)
    }

    // ----------------------------------------------------------------
    // Switching and entry effects
    // ----------------------------------------------------------------

    fn announce_switch(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        let party = self.side(pos.side).active[usize::from(pos.slot)];
        let c = self.combatant_mut(pos);
        c.reset_volatile();
        c.participated = true;
        events.push(BattleEvent::SwitchedIn {
            pos,
            party: party as u8,
            species: c.creature.species.clone(),
            hp: c.hp(),
            max_hp: c.max_hp(),
        });
        // Every opposing creature that faces this one participates.
        for opp in self.opponents(pos) {
            self.combatant_mut(opp).participated = true;
        }
    }

    fn switch_in(&mut self, pos: Position, party: usize, events: &mut Vec<BattleEvent>) {
        self.combatant_mut(pos).reset_volatile();
        // Traps end when the trapping creature leaves.
        for other in self.positions() {
            if other != pos
                && self
                    .combatant(other)
                    .trapped
                    .is_some_and(|(by, _)| by == pos)
            {
                self.combatant_mut(other).trapped = None;
                events.push(BattleEvent::TrapEnded { pos: other });
            }
        }
        // So do escape blocks.
        for other in self.positions() {
            if other != pos && self.combatant(other).held_by == Some(pos) {
                self.combatant_mut(other).held_by = None;
            }
        }
        // Whoever was in love with the leaving creature gets over it.
        for other in self.positions() {
            if other != pos && self.combatant(other).attracted_to == Some(pos) {
                self.combatant_mut(other).attracted_to = None;
                events.push(BattleEvent::AttractionEnded { pos: other });
            }
        }
        // Gen 1 screens belong to the creature that set them.
        let side = &mut self.sides[pos.side as usize];
        let gone: Vec<Screen> = side
            .screens
            .iter()
            .filter(|s| s.turns.is_none() && s.owner == pos.slot)
            .map(|s| s.screen)
            .collect();
        side.screens
            .retain(|s| !(s.turns.is_none() && s.owner == pos.slot));
        for screen in gone {
            events.push(BattleEvent::ScreenDown {
                side: pos.side,
                screen,
            });
        }
        self.sides[pos.side as usize].active[usize::from(pos.slot)] = party;
        self.announce_switch(pos, events);
    }

    /// Entry hazards hurt a creature entering the field (concept §8.4).
    fn entry_hazards(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        let hazards = self.side(pos.side).hazards.clone();
        for (hazard, layers) in hazards {
            let c = self.combatant(pos);
            if c.is_fainted() || layers == 0 {
                return;
            }
            let max = u32::from(c.max_hp());
            let grounded = !c.types.contains(&Type::Flying)
                && !c.ability(|a| {
                    matches!(
                        a,
                        AbilityEffect::TypeImmunity {
                            ty: Type::Ground,
                            ..
                        }
                    )
                });
            let amount = match hazard {
                Hazard::ToxicSpikes => {
                    if !grounded {
                        continue;
                    }
                    if c.types.contains(&Type::Poison) {
                        self.sides[usize::from(pos.side)]
                            .hazards
                            .retain(|(h, _)| *h != hazard);
                        events.push(BattleEvent::HazardCleared {
                            side: pos.side,
                            hazard,
                        });
                    } else {
                        let status = if layers >= 2 {
                            NonVolatileStatus::BadPoison
                        } else {
                            NonVolatileStatus::Poison
                        };
                        self.inflict(pos, status, events);
                    }
                    continue;
                }
                Hazard::Spikes => {
                    if !grounded {
                        continue;
                    }
                    match layers {
                        1 => max / 8,
                        2 => max / 6,
                        _ => max / 4,
                    }
                }
                Hazard::StealthRock => {
                    let eff = effectiveness(&self.profile, Type::Rock, &c.types);
                    max * u32::from(eff.0) / 32
                }
            };
            let c = self.combatant_mut(pos);
            let dealt = c.damage(amount.max(1));
            events.push(BattleEvent::HazardDamage {
                pos,
                hazard,
                amount: dealt,
                hp: c.hp(),
            });
        }
    }

    fn on_entry(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        self.entry_hazards(pos, events);
        if self.combatant(pos).is_fainted() {
            return;
        }
        let effects = self.combatant(pos).ability_effects.clone();
        for effect in effects {
            match effect {
                AbilityEffect::EntryStatChange { stat, stages } => {
                    self.announce_ability(pos, events);
                    for opp in self.opponents(pos) {
                        if stages < 0 && self.misted(pos, opp) {
                            events.push(BattleEvent::MistProtected { pos: opp });
                        } else if stages < 0 && self.keeps_stat(pos, opp, stat) {
                            self.announce_ability(opp, events);
                            events.push(BattleEvent::StatDropPrevented { pos: opp });
                        } else {
                            self.change_stage(opp, stat, stages, events);
                        }
                    }
                }
                AbilityEffect::EntryWeather { weather }
                    if self.weather.map(|(w, _)| w) != Some(weather) =>
                {
                    self.announce_ability(pos, events);
                    // Ability weather lasts indefinitely until gen 6.
                    let turns = (self.profile.gen_no() >= 6).then_some(5);
                    self.set_weather(weather, turns, events);
                }
                _ => {}
            }
        }
    }

    fn announce_ability(&self, pos: Position, events: &mut Vec<BattleEvent>) {
        if let Some(ability) = self.combatant(pos).current_ability() {
            events.push(BattleEvent::AbilityActivated {
                pos,
                ability: ability.clone(),
            });
        }
    }

    fn set_weather(
        &mut self,
        weather: Weather,
        turns: Option<u8>,
        events: &mut Vec<BattleEvent>,
    ) -> bool {
        let available = match weather {
            Weather::Hail => self.profile.gen_no() >= 3,
            _ => self.profile.gen_no() >= 2,
        };
        if !available || self.weather.map(|(w, _)| w) == Some(weather) {
            return false;
        }
        self.weather = Some((weather, turns));
        events.push(BattleEvent::WeatherStarted { weather });
        true
    }

    // ----------------------------------------------------------------
    // Actions
    // ----------------------------------------------------------------

    fn try_run(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        self.escape_attempts += 1;
        let own = self.speed_of(pos);
        let foe = self
            .opponents(pos)
            .into_iter()
            .map(|p| self.speed_of(p))
            .max()
            .unwrap_or(0)
            .max(1);
        let escaped = match escape(&self.profile, own, foe, self.escape_attempts) {
            _ if self.has_escape(pos) => true,
            Escape::Certain => true,
            Escape::Chance(f) => self.rng.below(256) < f,
        };
        if escaped {
            self.finish(Outcome::Fled { side: pos.side }, events);
        } else {
            events.push(BattleEvent::FleeFailed { side: pos.side });
        }
    }

    fn use_item(
        &mut self,
        dex: &dyn Dex,
        pos: Position,
        item: &ContentId,
        party: Option<u8>,
        events: &mut Vec<BattleEvent>,
    ) {
        let Some(effect) = dex.item(item).and_then(|d| d.use_effect.clone()) else {
            return;
        };
        if self.side(pos.side).bag_count(item) == 0 {
            return;
        }
        self.sides[pos.side as usize].take_item(item);
        events.push(BattleEvent::ItemUsed {
            side: pos.side,
            item: item.clone(),
            party,
        });
        let side = pos.side as usize;
        let member = party.map(usize::from);
        match effect {
            UseEffect::Ball {
                modifier,
                bonus,
                after_catch,
            } => {
                let modifier = modifier.map(|m| self.ball_modifier(pos, m, &bonus));
                self.throw_ball(dex, pos, item, modifier, &after_catch, events);
            }
            // Rejected by validation.
            UseEffect::Evolve
            | UseEffect::Fish { .. }
            | UseEffect::Repel { .. }
            | UseEffect::Bike
            | UseEffect::Treat
            | UseEffect::TeachMove { .. } => {}
            UseEffect::StatBoost { stat, stages } => self.change_stage(pos, stat, stages, events),
            UseEffect::Focus => {
                if self.combatant(pos).focused {
                    events.push(BattleEvent::StatusFailed { pos });
                } else {
                    self.combatant_mut(pos).focused = true;
                    events.push(BattleEvent::Focused { pos });
                }
            }
            UseEffect::HealHp { amount } => {
                let Some(i) = member else { return };
                let c = &mut self.sides[side].party[i];
                let amount = amount.map_or(u32::from(c.max_hp()), u32::from);
                let healed = c.heal(amount);
                let hp = c.hp();
                if let Some(slot) = self.side(pos.side).active.iter().position(|a| *a == i) {
                    events.push(BattleEvent::Healed {
                        pos: Position::new(pos.side, slot as u8),
                        amount: healed,
                        hp,
                    });
                }
            }
            UseEffect::CureStatus { .. } => {
                let Some(i) = member else { return };
                let c = &mut self.sides[side].party[i];
                if let Some(status) = c.creature.status.take() {
                    c.sleep_turns = 0;
                    c.toxic_counter = 0;
                    if let Some(slot) = self.side(pos.side).active.iter().position(|a| *a == i) {
                        events.push(BattleEvent::StatusCured {
                            pos: Position::new(pos.side, slot as u8),
                            status,
                        });
                    }
                }
            }
            UseEffect::Revive { denominator } => {
                let Some(i) = member else { return };
                let c = &mut self.sides[side].party[i];
                let amount = (u32::from(c.max_hp()) / u32::from(denominator.max(1))).max(1);
                c.creature.status = None;
                c.heal(amount);
                events.push(BattleEvent::Revived {
                    side: pos.side,
                    party: i as u8,
                    hp: c.hp(),
                });
            }
            UseEffect::RestorePp { amount } => {
                let Some(i) = member else { return };
                for m in &mut self.sides[side].party[i].creature.moves {
                    m.pp = m.pp.saturating_add(amount).min(m.max_pp);
                }
                events.push(BattleEvent::PpRestored {
                    side: pos.side,
                    party: i as u8,
                });
            }
        }
    }

    /// The catch modifier of a ball against the wild opponent of `pos`:
    /// the base modifier or the best applicable [`BallBonus`].
    fn ball_modifier(&self, pos: Position, base: u32, bonus: &[BallBonus]) -> u32 {
        let Some(target) = self.opponents(pos).first().copied() else {
            return base;
        };
        let c = self.combatant(target);
        let elapsed = self.turn.saturating_sub(1);
        bonus
            .iter()
            .filter_map(|b| match b {
                BallBonus::TargetType { types, modifier } => c
                    .types
                    .iter()
                    .any(|t| types.contains(t))
                    .then_some(*modifier),
                BallBonus::FirstTurn { modifier } => (elapsed == 0).then_some(*modifier),
                BallBonus::Turns { per_turn, max } => Some(
                    per_turn
                        .saturating_mul(elapsed)
                        .saturating_add(4096)
                        .min(*max),
                ),
                BallBonus::LowLevel { level, per_level } => {
                    (c.creature.level < *level).then(|| {
                        per_level
                            .saturating_mul(u32::from(level - c.creature.level))
                            .max(4096)
                    })
                }
                BallBonus::Setting { settings, modifier } => settings
                    .iter()
                    .any(|s| self.settings.contains(s))
                    .then_some(*modifier),
                BallBonus::Caught { modifier } => self
                    .caught_before
                    .contains(&c.creature.species)
                    .then_some(*modifier),
            })
            .fold(base, u32::max)
    }

    fn throw_ball(
        &mut self,
        dex: &dyn Dex,
        pos: Position,
        ball: &ContentId,
        modifier: Option<u32>,
        after_catch: &[CatchEffect],
        events: &mut Vec<BattleEvent>,
    ) {
        let Some(target) = self.opponents(pos).first().copied() else {
            return;
        };
        let c = self.combatant(target);
        let catch_rate = dex
            .species(&c.creature.species)
            .map_or(255, |s| s.catch_rate);
        let result = match modifier {
            None => Ok(monforge_rules::capture::CaptureResult {
                caught: true,
                shakes: 3,
                critical: false,
            }),
            Some(ball_modifier) => {
                let input = CaptureInput {
                    max_hp: c.max_hp(),
                    current_hp: c.hp(),
                    catch_rate,
                    ball_modifier,
                    status: c.creature.status,
                    caught_species: self.caught_species,
                };
                attempt_capture(&self.profile, &input, &mut self.rng)
            }
        };
        let Ok(result) = result else { return };
        events.push(BattleEvent::CaptureAttempt {
            target,
            shakes: result.shakes,
            caught: result.caught,
            critical: result.critical,
        });
        if result.caught {
            // The creature remembers its ball; the ball may treat it.
            let c = self.combatant_mut(target);
            c.creature.origin.ball = Some(ball.clone());
            for effect in after_catch {
                match effect {
                    CatchEffect::Heal => {
                        c.creature.current_hp = c.max_hp();
                        c.creature.status = None;
                        for m in &mut c.creature.moves {
                            m.pp = m.max_pp;
                        }
                    }
                    CatchEffect::Friendship { value } => c.creature.friendship = *value,
                    // Applies to later gains (rules::evolution::gain_friendship).
                    CatchEffect::FriendshipBonus { .. } => {}
                }
            }
            let party = self.side(target.side).active[usize::from(target.slot)] as u8;
            self.finish(
                Outcome::Caught {
                    side: pos.side,
                    party,
                },
                events,
            );
        }
    }

    /// Checks sleep, freeze, flinch and paralysis. Returns `false` if the
    /// creature cannot act this turn.
    fn can_act(&mut self, pos: Position, events: &mut Vec<BattleEvent>) -> bool {
        let thaw = self.profile.thaw_percent();
        let gen1 = self.profile.gen_no() == 1;
        let roll_thaw = self.rng.percent(thaw);
        let roll_para = self.rng.below(4) == 0;
        let c = self.combatant_mut(pos);
        match c.creature.status {
            Some(NonVolatileStatus::Sleep) => {
                c.sleep_turns = c.sleep_turns.saturating_sub(1);
                if c.sleep_turns == 0 {
                    c.creature.status = None;
                    events.push(BattleEvent::WokeUp { pos });
                    if gen1 {
                        return false;
                    }
                } else {
                    events.push(BattleEvent::FastAsleep { pos });
                    return false;
                }
            }
            Some(NonVolatileStatus::Freeze) => {
                if roll_thaw {
                    c.creature.status = None;
                    events.push(BattleEvent::Thawed { pos });
                } else {
                    events.push(BattleEvent::FrozenSolid { pos });
                    return false;
                }
            }
            _ => {}
        }
        if c.flinched {
            c.flinched = false;
            events.push(BattleEvent::Flinched { pos });
            return false;
        }
        if !self.confusion_check(pos, events) || !self.attraction_check(pos, events) {
            return false;
        }
        let c = self.combatant_mut(pos);
        if c.creature.status == Some(NonVolatileStatus::Paralysis) && roll_para {
            events.push(BattleEvent::FullyParalyzed { pos });
            return false;
        }
        true
    }

    /// Confusion before acting (concept §8.3): counts down, then the
    /// creature may hit itself with a typeless 40-power physical attack.
    /// Random numbers are only drawn while confused. Returns `false` if
    /// the creature hurt itself.
    fn confusion_check(&mut self, pos: Position, events: &mut Vec<BattleEvent>) -> bool {
        if self.combatant(pos).confusion_turns == 0 {
            return true;
        }
        let c = self.combatant_mut(pos);
        c.confusion_turns -= 1;
        if c.confusion_turns == 0 {
            events.push(BattleEvent::ConfusionEnded { pos });
            return true;
        }
        events.push(BattleEvent::IsConfused { pos });
        if !self.rng.percent(self.profile.confusion_self_hit_percent()) {
            return true;
        }
        let c = self.combatant(pos);
        let attack = apply_stage(u32::from(c.stats.attack), c.stage(BattleStat::Attack));
        let defense = apply_stage(u32::from(c.stats.defense), c.stage(BattleStat::Defense));
        let input = DamageInput {
            level: c.creature.level,
            power: 40,
            attack,
            defense,
            stab: false,
            adaptability: false,
            effectiveness: Effectiveness::NEUTRAL,
            critical: false,
            burned_physical: c.creature.status == Some(NonVolatileStatus::Burn),
            spread: false,
            weather: Default::default(),
            roll: 0,
            final_modifier: 4096,
        };
        let (lo, hi, _) = self.profile.damage_roll();
        let roll = self.rng.range_inclusive(lo, hi);
        let dmg = calc_damage(&self.profile, &DamageInput { roll, ..input });
        let c = self.combatant_mut(pos);
        let amount = c.damage(dmg);
        events.push(BattleEvent::HurtItself {
            pos,
            amount,
            hp: c.hp(),
        });
        false
    }

    /// Infatuation before acting (Gen 2+): half of the time the creature
    /// does not attack. Ends when the other creature has left the field.
    fn attraction_check(&mut self, pos: Position, events: &mut Vec<BattleEvent>) -> bool {
        let Some(by) = self.combatant(pos).attracted_to else {
            return true;
        };
        let present = usize::from(by.slot) < self.side(by.side).active.len()
            && !self.combatant(by).is_fainted();
        if !present {
            self.combatant_mut(pos).attracted_to = None;
            events.push(BattleEvent::AttractionEnded { pos });
            return true;
        }
        if self.rng.percent(50) {
            events.push(BattleEvent::ImmobilizedByLove { pos, by });
            return false;
        }
        true
    }

    /// Confuses a creature. Returns whether it stuck.
    fn confuse(&mut self, pos: Position, events: &mut Vec<BattleEvent>) -> bool {
        let c = self.combatant(pos);
        if c.confusion_turns > 0 || c.immune_to(Volatile::Confusion) {
            return false;
        }
        let (lo, hi) = self.profile.confusion_turns();
        // One extra: the counter is decremented before every attempt.
        let turns = self.rng.range_inclusive(lo, hi) as u8 + 1;
        self.combatant_mut(pos).confusion_turns = turns;
        events.push(BattleEvent::Confused { pos });
        true
    }

    /// Makes `pos` fall in love with `by` if their genders allow it.
    fn attract(&mut self, pos: Position, by: Position, events: &mut Vec<BattleEvent>) -> bool {
        use monforge_domain::Gender;
        let (a, b) = (
            self.combatant(pos).creature.identity.gender,
            self.combatant(by).creature.identity.gender,
        );
        let opposite = matches!(
            (a, b),
            (Gender::Male, Gender::Female) | (Gender::Female, Gender::Male)
        );
        let c = self.combatant(pos);
        if !self.profile.has_attraction()
            || !opposite
            || c.attracted_to.is_some()
            || c.immune_to(Volatile::Attraction)
        {
            return false;
        }
        self.combatant_mut(pos).attracted_to = Some(by);
        events.push(BattleEvent::Attracted { pos, by });
        true
    }

    /// Resolves the targets of a move (concept §8.2 targeting rules).
    fn resolve_targets(
        &self,
        user: Position,
        mv: &MoveDef,
        chosen: Option<Position>,
    ) -> Vec<Position> {
        let alive = |p: &Position| {
            usize::from(p.slot) < self.side(p.side).active.len() && !self.combatant(*p).is_fainted()
        };
        match mv.target {
            MoveTarget::User => vec![user],
            MoveTarget::Field => Vec::new(),
            MoveTarget::Ally => self.ally(user).filter(alive).into_iter().collect(),
            MoveTarget::AllOpponents => self.adjacent_opponents(user),
            MoveTarget::AllOthers => self
                .live_positions()
                .into_iter()
                .filter(|p| *p != user && self.adjacent(user, *p))
                .collect(),
            MoveTarget::Opponent => {
                if let Some(t) =
                    chosen.filter(|t| *t != user && alive(t) && self.adjacent(user, *t))
                {
                    return vec![t];
                }
                // Retarget: prefer the opponent facing the user.
                let col = self.column(user);
                let mut opps = self.adjacent_opponents(user);
                opps.sort_by_key(|p| ((self.column(*p) - col).abs(), p.slot));
                opps.into_iter().take(1).collect()
            }
        }
    }

    fn use_move(
        &mut self,
        dex: &dyn Dex,
        user: Position,
        slot: Option<u8>,
        chosen: Option<Position>,
        events: &mut Vec<BattleEvent>,
    ) {
        if self.combatant(user).is_fainted() {
            return;
        }
        // The strike of a charged move (an interrupted charge is lost).
        let striking = self.combatant_mut(user).charging.take().is_some();
        self.combatant_mut(user).vanished = None;
        if !self.can_act(user, events) {
            // Confusion may have knocked the user out.
            self.check_faint(dex, user, events);
            return;
        }
        let struggle_move = slot.is_none();
        if let Some(slot) = slot
            && let Some(reason) = self.move_block(user, slot)
        {
            if let Some(m) = self.combatant(user).creature.moves.get(usize::from(slot)) {
                events.push(BattleEvent::MoveBlocked {
                    pos: user,
                    move_id: m.id.clone(),
                    reason,
                });
            }
            return;
        }
        self.combatant_mut(user).last_move = slot;
        let mv: MoveDef = match slot {
            Some(slot) => {
                let c = self.combatant_mut(user);
                if c.choice_stat().is_some() && c.choice_lock.is_none() {
                    c.choice_lock = Some(slot);
                }
                let Some(MoveSlot { id, pp, .. }) = c.creature.moves.get_mut(usize::from(slot))
                else {
                    return;
                };
                // PP are paid on the charging turn only.
                if !striking {
                    *pp = pp.saturating_sub(1);
                }
                let Some(def) = dex.move_def(id) else { return };
                events.push(BattleEvent::MoveUsed {
                    pos: user,
                    move_id: def.id.clone(),
                });
                let charge = def.effects.iter().find_map(|e| match e {
                    MoveEffect::Charge { skip_in, vanish } => Some((*skip_in, *vanish)),
                    _ => None,
                });
                let weather = self.weather.map(|(w, _)| w);
                if let Some((skip_in, vanish)) = charge
                    && !striking
                    && (skip_in.is_none() || skip_in != weather)
                {
                    let c = self.combatant_mut(user);
                    c.charging = Some((slot, chosen));
                    c.vanished = vanish;
                    events.push(BattleEvent::Charging {
                        pos: user,
                        move_id: def.id.clone(),
                    });
                    return;
                }
                def.clone()
            }
            None => {
                events.push(BattleEvent::Struggled { pos: user });
                struggle()
            }
        };
        let mv = self.weather_adjusted(mv);

        let targets = self.resolve_targets(user, &mv, chosen);
        if targets.is_empty() && mv.target != MoveTarget::Field {
            events.push(BattleEvent::NoTarget { pos: user });
            return;
        }
        let spread = mv.target.is_spread() && targets.len() > 1;
        let damaging = mv.category != MoveCategory::Status;

        let mut total = 0u32;
        let mut hit_any = false;
        for target in targets.iter().copied() {
            if self.is_over() || self.combatant(target).is_fainted() {
                continue;
            }
            if target != user {
                if !self.reaches(target, &mv) || !self.accuracy_check(user, target, &mv) {
                    events.push(BattleEvent::Missed { pos: user, target });
                    continue;
                }
                if !struggle_move && self.absorbed_by_ability(target, &mv, events) {
                    continue;
                }
            }
            if damaging {
                let hit = Hit {
                    user,
                    target,
                    mv: &mv,
                    typeless: struggle_move,
                    spread,
                };
                match self.deal_damage(&hit, events) {
                    Some(d) => total += d,
                    None => continue, // immune
                }
                if mv.makes_contact {
                    self.contact_abilities(user, target, events);
                }
                self.pinch_items(target, events);
            }
            hit_any = true;
            self.target_effects(dex, user, target, &mv, events);
        }
        if hit_any || targets.is_empty() {
            self.user_effects(user, &mv, total, events);
        }
        if hit_any
            && self.profile.has_pivot_moves()
            && mv.effects.iter().any(|e| matches!(e, MoveEffect::Pivot))
        {
            self.combatant_mut(user).pivot_ready = true;
        }
        if damaging && total > 0 && !struggle_move {
            let c = self.combatant(user);
            if !c.is_fainted() && c.held(|h| matches!(h, HeldEffect::LifeOrb)) {
                let amount = (u32::from(c.max_hp()) / 10).max(1);
                self.recoil(user, amount, events);
            }
        }
        if struggle_move && total > 0 {
            let amount = if self.profile.gen_no() >= 4 {
                u32::from(self.combatant(user).max_hp()) / 4
            } else {
                total / 2
            };
            self.recoil(user, amount.max(1), events);
        }
        self.pinch_items(user, events);
        for pos in targets.into_iter().chain([user]) {
            self.check_faint(dex, pos, events);
        }
    }

    /// The move can reach `target`: it is not vanished, or the move
    /// reaches its hiding place (Gen 2+).
    fn reaches(&self, target: Position, mv: &MoveDef) -> bool {
        let Some(v) = self.combatant(target).vanished else {
            return true;
        };
        self.profile.has_vanish_hits()
            && mv
                .effects
                .iter()
                .any(|e| matches!(e, MoveEffect::HitsVanished { vanish, .. } if *vanish == v))
    }

    /// Switches the user out after a pivot move hit (concept §8.3).
    fn pivot(
        &mut self,
        dex: &dyn Dex,
        user: Position,
        switch_to: Option<u8>,
        events: &mut Vec<BattleEvent>,
    ) {
        let hit = self.combatant(user).pivot_ready;
        self.combatant_mut(user).pivot_ready = false;
        if !hit || self.is_over() || self.combatant(user).is_fainted() {
            return;
        }
        let reserves = self.side(user.side).reserves();
        let Some(party) = switch_to
            .map(usize::from)
            .filter(|p| reserves.contains(p))
            .or_else(|| reserves.first().copied())
        else {
            return;
        };
        events.push(BattleEvent::Pivoted { pos: user });
        self.switch_in(user, party, events);
        self.on_entry(user, events);
        self.check_faint(dex, user, events);
    }

    /// Rooted creatures are grounded from Gen 4: ground moves hit them
    /// despite a flying type or a ground-immunity ability.
    fn rooted_to_ground(&self, pos: Position) -> bool {
        self.profile.gen_no() >= 4 && self.combatant(pos).rooted
    }

    /// The current ability of `pos` cannot be changed by moves.
    fn ability_fixed(&self, dex: &dyn Dex, pos: Position) -> bool {
        self.combatant(pos)
            .current_ability()
            .and_then(|a| dex.ability(a))
            .is_some_and(|def| def.fixed)
    }

    /// Absorb/immunity abilities. Returns `true` if the move was stopped.
    fn absorbed_by_ability(
        &mut self,
        target: Position,
        mv: &MoveDef,
        events: &mut Vec<BattleEvent>,
    ) -> bool {
        if mv.sound
            && self
                .combatant(target)
                .ability(|a| matches!(a, AbilityEffect::SoundImmunity))
        {
            self.announce_ability(target, events);
            events.push(BattleEvent::NoEffect { target });
            return true;
        }
        let grounded = self.rooted_to_ground(target);
        let found = self
            .combatant(target)
            .ability_effects
            .iter()
            .find_map(|e| match e {
                AbilityEffect::TypeImmunity {
                    ty,
                    heal_denominator,
                } if *ty == mv.ty && !(grounded && *ty == Type::Ground) => Some(*heal_denominator),
                _ => None,
            });
        let Some(heal) = found else { return false };
        self.announce_ability(target, events);
        match heal {
            Some(den) => {
                let c = self.combatant_mut(target);
                let amount = u32::from(c.max_hp()) / u32::from(den.max(1));
                let healed = c.heal(amount);
                let hp = c.hp();
                events.push(BattleEvent::Healed {
                    pos: target,
                    amount: healed,
                    hp,
                });
            }
            None => events.push(BattleEvent::NoEffect { target }),
        }
        true
    }

    /// Applies weather-dependent accuracy, power and type (concept §8.3).
    fn weather_adjusted(&self, mut mv: MoveDef) -> MoveDef {
        let Some((weather, _)) = self.weather else {
            return mv;
        };
        for e in mv.effects.clone() {
            match e {
                MoveEffect::WeatherAccuracy {
                    weather: w,
                    accuracy,
                } if w == weather => {
                    mv.accuracy = accuracy;
                }
                MoveEffect::WeatherPower {
                    weather: w,
                    percent,
                } if w == weather => {
                    let p = u32::from(mv.power) * u32::from(percent) / 100;
                    mv.power = p.min(u32::from(u16::MAX)) as u16;
                }
                MoveEffect::WeatherBall => {
                    mv.ty = match weather {
                        Weather::Rain => Type::Water,
                        Weather::Sun => Type::Fire,
                        Weather::Sandstorm => Type::Rock,
                        Weather::Hail => Type::Ice,
                    };
                    mv.power = mv.power.saturating_mul(2);
                }
                _ => {}
            }
        }
        mv
    }

    fn accuracy_check(&mut self, user: Position, target: Position, mv: &MoveDef) -> bool {
        let Some(acc) = mv.accuracy else { return true };
        let accuracy = self.combatant(user).stage(BattleStat::Accuracy);
        let evasion = self.combatant(target).stage(BattleStat::Evasion);
        if self.profile.gen_no() <= 2 {
            // Accuracy then evasion, each truncated, out of 256.
            let threshold = hit_threshold_classic(&self.profile, acc, accuracy, evasion);
            if self.profile.gen1_miss_quirk() {
                // Capped at 255: even 100 % misses 1/256.
                return self.rng.below(256) < threshold;
            }
            // Without the quirk, a full threshold always hits (the roll
            // still happens, keeping the random stream independent of it).
            let roll = self.rng.below(256);
            return threshold >= 255 || roll < threshold;
        }
        let (n, d) = accuracy_stage(&self.profile, accuracy - evasion);
        let chance = u32::from(acc) * n / d;
        self.rng.below(100) < chance
    }

    fn is_physical(&self, mv: &MoveDef) -> bool {
        if self.profile.split_by_move() {
            mv.category == MoveCategory::Physical
        } else {
            mv.ty.is_physical_by_type()
        }
    }

    fn weather_modifier(&self, ty: Type) -> WeatherModifier {
        match (self.weather.map(|(w, _)| w), ty) {
            (Some(Weather::Rain), Type::Water) | (Some(Weather::Sun), Type::Fire) => {
                WeatherModifier::Boosted
            }
            (Some(Weather::Rain), Type::Fire) | (Some(Weather::Sun), Type::Water) => {
                WeatherModifier::Weakened
            }
            _ => WeatherModifier::None,
        }
    }

    /// Base power after ability and held-item power modifiers.
    fn modified_power(&self, user: Position, mv: &MoveDef) -> u16 {
        let c = self.combatant(user);
        let mut power = u32::from(mv.power);
        for e in &c.ability_effects {
            match e {
                AbilityEffect::Technician { max_power } if mv.power <= *max_power => {
                    power = power * 3 / 2;
                }
                AbilityEffect::PinchBoost { ty }
                    if *ty == mv.ty && u32::from(c.hp()) * 3 <= u32::from(c.max_hp()) =>
                {
                    power = power * 3 / 2;
                }
                _ => {}
            }
        }
        for h in &c.held_effects {
            if let HeldEffect::TypeBoost { ty, percent } = h
                && *ty == mv.ty
            {
                power = power * (100 + u32::from(*percent)) / 100;
            }
        }
        power.min(u32::from(u16::MAX)) as u16
    }

    /// Returns total damage dealt, or `None` if the target is immune.
    fn deal_damage(&mut self, hit: &Hit<'_>, events: &mut Vec<BattleEvent>) -> Option<u32> {
        let Hit {
            user,
            target,
            mv,
            typeless,
            spread,
        } = *hit;
        let eff = if typeless {
            Effectiveness::NEUTRAL
        } else if mv.ty == Type::Ground && self.rooted_to_ground(target) {
            // Roots pull flying creatures down (Gen 4+).
            let types: Vec<Type> = self
                .combatant(target)
                .types
                .iter()
                .copied()
                .filter(|t| *t != Type::Flying)
                .collect();
            if types.is_empty() {
                Effectiveness::NEUTRAL
            } else {
                effectiveness(&self.profile, mv.ty, &types)
            }
        } else {
            effectiveness(&self.profile, mv.ty, &self.combatant(target).types)
        };
        if eff.is_immune() {
            events.push(BattleEvent::NoEffect { target });
            return None;
        }
        let hits = self.hit_count(mv);
        let physical = self.is_physical(mv);
        let crit_stage = u8::from(mv.effects.iter().any(|e| matches!(e, MoveEffect::HighCrit)))
            + u8::from(
                self.combatant(user)
                    .held(|h| matches!(h, HeldEffect::ScopeLens)),
            )
            + if self.combatant(user).focused {
                self.profile.focus_energy_stages()
            } else {
                0
            };
        let mut power = if typeless {
            mv.power
        } else {
            self.modified_power(user, mv)
        };
        if let Some(v) = self.combatant(target).vanished
            && mv.effects.contains(&MoveEffect::HitsVanished {
                vanish: v,
                double: true,
            })
        {
            power = power.saturating_mul(2);
        }
        if self.profile.has_pursuit()
            && mv.effects.contains(&MoveEffect::Pursuit)
            && self.switching.contains(&target)
        {
            power = power.saturating_mul(2);
        }
        if self.profile.knock_off_boost()
            && mv.effects.contains(&MoveEffect::KnockOff)
            && self.combatant(target).active_item().is_some()
        {
            power = power.saturating_mul(3) / 2;
        }
        let weather = if typeless {
            WeatherModifier::None
        } else {
            self.weather_modifier(mv.ty)
        };
        let mut total = 0;
        let mut landed = 0;
        for _ in 0..hits {
            if self.combatant(target).is_fainted() {
                break;
            }
            let crit_immune = self
                .combatant(target)
                .ability(|a| matches!(a, AbilityEffect::CritImmunity));
            let critical = self.roll_crit(user, crit_stage) && !crit_immune;
            let (u, t) = (self.combatant(user), self.combatant(target));
            let (a_kind, d_kind) = if physical {
                (BattleStat::Attack, BattleStat::Defense)
            } else {
                (BattleStat::SpAttack, BattleStat::SpDefense)
            };
            let stat = |c: &Combatant, s: BattleStat| match s {
                BattleStat::Attack => c.stats.attack,
                BattleStat::Defense => c.stats.defense,
                BattleStat::SpAttack => c.stats.sp_attack,
                _ => c.stats.sp_defense,
            };
            let (mut a_stage, mut d_stage) = (u.stage(a_kind), t.stage(d_kind));
            // Which stages and screens a critical hit ignores depends on
            // the generation (concept §8.3).
            let mut crit_bypass = critical;
            if critical {
                match self.profile.crit_stages() {
                    CritStages::All => (a_stage, d_stage) = (0, 0),
                    CritStages::AllUnlessAttackerAhead if a_stage <= d_stage => {
                        (a_stage, d_stage) = (0, 0);
                    }
                    CritStages::AllUnlessAttackerAhead => crit_bypass = false,
                    CritStages::Unfavourable => {
                        a_stage = a_stage.max(0);
                        d_stage = d_stage.min(0);
                    }
                }
            }
            let mut attack = apply_stage(u32::from(stat(u, a_kind)), a_stage);
            if u.choice_stat() == Some(a_kind) {
                attack = attack * 3 / 2;
            }
            let mut defense = apply_stage(u32::from(stat(t, d_kind)), d_stage);
            // Screens: ignored by critical hits (concept §8.4).
            let screen = if physical {
                Screen::Reflect
            } else {
                Screen::LightScreen
            };
            let screened = !crit_bypass && self.side(target.side).has_screen(screen);
            if screened && self.profile.screens_double_defense() {
                defense *= 2;
            }
            if !physical
                && self.profile.gen_no() >= 4
                && self.weather.map(|(w, _)| w) == Some(Weather::Sandstorm)
                && t.types.contains(&Type::Rock)
            {
                defense = defense * 3 / 2;
            }
            let mut final_modifier = if u.held(|h| matches!(h, HeldEffect::LifeOrb)) {
                5324
            } else {
                4096
            };
            if screened && !self.profile.screens_double_defense() {
                // Half damage; two thirds with partners on the field.
                let partners = self.live_slots(target.side).len() > 1;
                let m = if partners { 2732 } else { 2048 };
                final_modifier = final_modifier * m / 4096;
            }
            let input = DamageInput {
                level: u.creature.level,
                power,
                attack,
                defense,
                stab: !typeless && u.types.contains(&mv.ty),
                adaptability: u.ability(|a| matches!(a, AbilityEffect::Adaptability)),
                effectiveness: eff,
                critical,
                // Gen 1 critical hits also ignore the burn penalty.
                burned_physical: physical
                    && u.creature.status == Some(NonVolatileStatus::Burn)
                    && !(critical && self.profile.crit_stages() == CritStages::All),
                spread,
                weather,
                roll: 0,
                final_modifier,
            };
            let (lo, hi, _) = self.profile.damage_roll();
            let roll = self.rng.range_inclusive(lo, hi);
            let mut dmg = calc_damage(&self.profile, &DamageInput { roll, ..input });
            let t = self.combatant(target);
            if t.hp() == t.max_hp() && dmg >= u32::from(t.hp()) && t.max_hp() > 1 {
                let sturdy =
                    self.profile.gen_no() >= 5 && t.ability(|a| matches!(a, AbilityEffect::Sturdy));
                let sash =
                    self.profile.gen_no() >= 4 && t.held(|h| matches!(h, HeldEffect::FocusSash));
                if sturdy || sash {
                    dmg = u32::from(t.hp()) - 1;
                    if sturdy {
                        self.announce_ability(target, events);
                    } else if let Some(item) = self.combatant_mut(target).consume_item() {
                        events.push(BattleEvent::HeldItemActivated { pos: target, item });
                    }
                    events.push(BattleEvent::Endured { pos: target });
                }
            }
            let t = self.combatant_mut(target);
            let dealt = t.damage(dmg);
            total += u32::from(dealt);
            landed += 1;
            events.push(BattleEvent::Damaged {
                target,
                amount: dealt,
                hp: t.hp(),
                critical,
                effectiveness: eff,
            });
        }
        if hits > 1 {
            events.push(BattleEvent::HitCount { hits: landed });
        }
        Some(total)
    }

    fn hit_count(&mut self, mv: &MoveDef) -> u8 {
        let Some((min, max)) = mv.effects.iter().find_map(|e| match e {
            MoveEffect::MultiHit { min, max } => Some((*min, *max)),
            _ => None,
        }) else {
            return 1;
        };
        if min >= max {
            return min.max(1);
        }
        if (min, max) == (2, 5) {
            // Weighted distribution for 2–5 hit moves.
            let r = self.rng.below(1000);
            let table: [u32; 4] = if self.profile.gen_no() >= 5 {
                [350, 700, 850, 1000]
            } else {
                [375, 750, 875, 1000]
            };
            return 2 + table.iter().position(|t| r < *t).unwrap_or(3) as u8;
        }
        self.rng.range_inclusive(u32::from(min), u32::from(max)) as u8
    }

    fn roll_crit(&mut self, user: Position, stage: u8) -> bool {
        if self.profile.gen_no() == 1 {
            // Gen 1: based on the species' base speed (T = base / 2, high
            // critical-hit moves 8×, at most 255) out of 256.
            let c = self.combatant(user);
            let speed = u32::from(if c.base_speed > 0 {
                c.base_speed
            } else {
                c.stats.speed
            });
            let mut chance = if stage > 0 { speed * 8 / 2 } else { speed / 2 };
            if c.focused {
                chance = if self.profile.gen1_focus_energy_bug() {
                    chance / 4
                } else {
                    chance * 4
                };
            }
            let chance = chance.min(255);
            return self.rng.below(256) < chance;
        }
        let (n, d) = self.profile.crit_chance(stage);
        self.rng.ratio(n, d)
    }

    /// Effects that apply to each hit target.
    fn target_effects(
        &mut self,
        dex: &dyn Dex,
        user: Position,
        target: Position,
        mv: &MoveDef,
        events: &mut Vec<BattleEvent>,
    ) {
        let is_status_move = mv.category == MoveCategory::Status;
        for effect in &mv.effects {
            if self.combatant(target).is_fainted() {
                return;
            }
            match effect {
                MoveEffect::StatChange(sc) if !sc.to_user => {
                    if self.rng.percent(u32::from(sc.chance)) {
                        if sc.stages < 0 && self.misted(user, target) {
                            if is_status_move {
                                events.push(BattleEvent::MistProtected { pos: target });
                            }
                        } else if sc.stages < 0 && self.keeps_stat(user, target, sc.stat) {
                            if is_status_move {
                                self.announce_ability(target, events);
                                events.push(BattleEvent::StatDropPrevented { pos: target });
                            }
                        } else {
                            self.change_stage(target, sc.stat, sc.stages, events);
                        }
                    }
                }
                MoveEffect::Status(st) => {
                    if self.rng.percent(u32::from(st.chance)) {
                        let ok = self.inflict(target, st.status, events);
                        if !ok && is_status_move {
                            events.push(BattleEvent::StatusFailed { pos: target });
                        }
                    }
                }
                MoveEffect::Confuse { chance } => {
                    if target != user && self.rng.percent(u32::from(*chance)) {
                        let ok = self.confuse(target, events);
                        if !ok && is_status_move {
                            events.push(BattleEvent::StatusFailed { pos: target });
                        }
                    }
                }
                MoveEffect::Attract => {
                    if target == user || !self.attract(target, user, events) {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    }
                }
                MoveEffect::LeechSeed if target != user => {
                    let c = self.combatant(target);
                    if c.seeded_by.is_some() || c.types.contains(&Type::Grass) {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        self.combatant_mut(target).seeded_by = Some(user);
                        events.push(BattleEvent::Seeded { pos: target });
                    }
                }
                MoveEffect::Disable if target != user => {
                    if !self.disable(target, events) {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    }
                }
                MoveEffect::Taunt if target != user => {
                    let c = self.combatant(target);
                    match self.profile.taunt_turns() {
                        Some((min, max)) if c.taunt.is_none() && !c.immune_to(Volatile::Taunt) => {
                            let slots = c
                                .creature
                                .moves
                                .iter()
                                .enumerate()
                                .filter(|(_, m)| {
                                    dex.move_def(&m.id)
                                        .is_some_and(|d| d.category == MoveCategory::Status)
                                })
                                .map(|(i, _)| i as u8)
                                .collect();
                            let turns = self.rng.range_inclusive(min, max) as u8;
                            self.combatant_mut(target).taunt = Some((turns, slots));
                            events.push(BattleEvent::Taunted { pos: target });
                        }
                        _ => events.push(BattleEvent::StatusFailed { pos: target }),
                    }
                }
                MoveEffect::Torment if target != user => {
                    if !self.profile.has_torment() || self.combatant(target).tormented {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        self.combatant_mut(target).tormented = true;
                        events.push(BattleEvent::Tormented { pos: target });
                    }
                }
                MoveEffect::Imprison => {
                    let c = self.combatant(user);
                    let shared = self.opponents(user).into_iter().any(|o| {
                        self.combatant(o)
                            .creature
                            .moves
                            .iter()
                            .any(|m| c.creature.moves.iter().any(|own| own.id == m.id))
                    });
                    if !self.profile.has_imprison()
                        || c.imprisoning
                        || (self.profile.imprison_needs_shared_move() && !shared)
                    {
                        events.push(BattleEvent::StatusFailed { pos: user });
                    } else {
                        self.combatant_mut(user).imprisoning = true;
                        events.push(BattleEvent::Imprisoned { pos: user });
                    }
                }
                MoveEffect::FocusEnergy => {
                    if self.combatant(user).focused {
                        events.push(BattleEvent::StatusFailed { pos: user });
                    } else {
                        self.combatant_mut(user).focused = true;
                        events.push(BattleEvent::Focused { pos: user });
                    }
                }
                MoveEffect::Root => {
                    if !self.profile.has_rooting() || self.combatant(user).rooted {
                        events.push(BattleEvent::StatusFailed { pos: user });
                    } else {
                        self.combatant_mut(user).rooted = true;
                        events.push(BattleEvent::Rooted { pos: user });
                    }
                }
                MoveEffect::Curse => {
                    self.curse(dex, user, target, events);
                }
                MoveEffect::Trap if target != user => {
                    if let Some((min, max)) = self.profile.trap_turns()
                        && self.combatant(target).trapped.is_none()
                    {
                        let turns = self.rng.range_inclusive(min, max) as u8;
                        self.combatant_mut(target).trapped = Some((user, turns));
                        events.push(BattleEvent::Trapped {
                            pos: target,
                            by: user,
                        });
                    }
                }
                MoveEffect::BlockEscape if target != user => {
                    let c = self.combatant(target);
                    let ghost =
                        self.profile.ghosts_escape_traps() && c.types.contains(&Type::Ghost);
                    if self.profile.gen_no() < 2 || c.held_by.is_some() || ghost {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        self.combatant_mut(target).held_by = Some(user);
                        events.push(BattleEvent::EscapeBlocked {
                            pos: target,
                            by: user,
                        });
                    }
                }
                MoveEffect::ForceSwitch if target != user => {
                    self.force_switch(dex, target, is_status_move, events);
                    return;
                }
                MoveEffect::SuppressAbility if target != user => {
                    let fixed = self.ability_fixed(dex, target);
                    let c = self.combatant_mut(target);
                    if fixed || c.battle_ability == Some(None) {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        c.set_ability(None, Vec::new());
                        events.push(BattleEvent::AbilitySuppressed { pos: target });
                    }
                }
                MoveEffect::SwapAbilities if target != user => {
                    let a = self.combatant(user);
                    let b = self.combatant(target);
                    let (a_id, b_id) = (a.current_ability().cloned(), b.current_ability().cloned());
                    if (a_id.is_none() && b_id.is_none())
                        || self.ability_fixed(dex, user)
                        || self.ability_fixed(dex, target)
                    {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        let (a_fx, b_fx) = (a.ability_effects.clone(), b.ability_effects.clone());
                        self.combatant_mut(user).set_ability(b_id, b_fx);
                        self.combatant_mut(target).set_ability(a_id, a_fx);
                        events.push(BattleEvent::AbilitiesSwapped {
                            pos: user,
                            with: target,
                        });
                    }
                }
                MoveEffect::SetAbility { ability } => {
                    let c = self.combatant(target);
                    let fixed = self.ability_fixed(dex, target);
                    match dex.ability(ability) {
                        Some(def)
                            if !fixed && !def.fixed && c.current_ability() != Some(ability) =>
                        {
                            let fx = def.effects.clone();
                            self.combatant_mut(target)
                                .set_ability(Some(ability.clone()), fx);
                            events.push(BattleEvent::AbilityChanged {
                                pos: target,
                                ability: ability.clone(),
                            });
                        }
                        _ => events.push(BattleEvent::StatusFailed { pos: target }),
                    }
                }
                MoveEffect::KnockOff | MoveEffect::StealItem | MoveEffect::SwapItems
                    if target != user
                        && self.combatant(target).active_item().is_some()
                        && self
                            .combatant(target)
                            .ability(|a| matches!(a, AbilityEffect::HoldFast)) =>
                {
                    events.push(BattleEvent::ItemHeldFast { pos: target });
                }
                MoveEffect::KnockOff if target != user => {
                    if let Some(item) = self.combatant(target).active_item().cloned() {
                        let c = self.combatant_mut(target);
                        c.item_knocked_off = true;
                        c.held_effects.clear();
                        c.choice_lock = None;
                        events.push(BattleEvent::ItemKnockedOff { pos: target, item });
                    }
                }
                MoveEffect::StealItem if target != user => {
                    let item = self.combatant(target).active_item().cloned();
                    match item {
                        Some(item) if self.combatant(user).creature.held_item.is_none() => {
                            let profile = self.profile.clone();
                            self.combatant_mut(target).set_item(&profile, dex, None);
                            self.combatant_mut(user)
                                .set_item(&profile, dex, Some(item.clone()));
                            events.push(BattleEvent::ItemStolen {
                                pos: user,
                                from: target,
                                item,
                            });
                        }
                        _ if is_status_move => {
                            events.push(BattleEvent::StatusFailed { pos: target })
                        }
                        _ => {}
                    }
                }
                MoveEffect::SwapItems if target != user => {
                    let mine = self.combatant(user).active_item().cloned();
                    let theirs = self.combatant(target).active_item().cloned();
                    let knocked = self.combatant(user).item_knocked_off
                        || self.combatant(target).item_knocked_off;
                    if knocked || (mine.is_none() && theirs.is_none()) {
                        events.push(BattleEvent::StatusFailed { pos: target });
                    } else {
                        let profile = self.profile.clone();
                        self.combatant_mut(user).set_item(&profile, dex, theirs);
                        self.combatant_mut(target).set_item(&profile, dex, mine);
                        events.push(BattleEvent::ItemsSwapped {
                            pos: user,
                            with: target,
                        });
                    }
                }
                MoveEffect::ClearField if self.profile.has_field_clearing() => {
                    let mut sides = vec![target.side];
                    if self.profile.field_clearing_reaches_user() && user.side != target.side {
                        sides.push(user.side);
                    }
                    for side in sides {
                        let s = &mut self.sides[usize::from(side)];
                        let hazards = std::mem::take(&mut s.hazards);
                        let mut screens = Vec::new();
                        if side == target.side {
                            screens = s
                                .screens
                                .iter()
                                .map(|sc| sc.screen)
                                .filter(|sc| *sc != Screen::Tailwind)
                                .collect();
                            s.screens.retain(|sc| sc.screen == Screen::Tailwind);
                        }
                        for screen in screens {
                            events.push(BattleEvent::ScreenDown { side, screen });
                        }
                        for (hazard, _) in hazards {
                            events.push(BattleEvent::HazardCleared { side, hazard });
                        }
                    }
                }
                MoveEffect::Flinch { chance } => {
                    let eligible = target != user
                        && !self.acted.contains(&target)
                        && !self.combatant(target).immune_to(Volatile::Flinch);
                    if eligible && self.rng.percent(u32::from(*chance)) {
                        self.combatant_mut(target).flinched = true;
                    }
                }
                _ => {}
            }
        }
    }

    /// Effects that apply once to the user.
    fn user_effects(
        &mut self,
        user: Position,
        mv: &MoveDef,
        damage: u32,
        events: &mut Vec<BattleEvent>,
    ) {
        for effect in &mv.effects {
            if self.combatant(user).is_fainted() {
                return;
            }
            match effect {
                MoveEffect::ClearHazards if self.profile.has_hazard_clearing() => {
                    let side = user.side;
                    let cleared = std::mem::take(&mut self.sides[usize::from(side)].hazards);
                    for (hazard, _) in cleared {
                        events.push(BattleEvent::HazardCleared { side, hazard });
                    }
                    let c = self.combatant_mut(user);
                    if c.trapped.take().is_some() {
                        events.push(BattleEvent::TrapEnded { pos: user });
                    }
                    if c.seeded_by.take().is_some() {
                        events.push(BattleEvent::SeedCleared { pos: user });
                    }
                }
                MoveEffect::StatChange(sc) if sc.to_user => {
                    if self.rng.percent(u32::from(sc.chance)) {
                        self.change_stage(user, sc.stat, sc.stages, events);
                    }
                }
                MoveEffect::Drain {
                    numerator,
                    denominator,
                } if damage > 0 => {
                    let amount =
                        (damage * u32::from(*numerator) / u32::from(*denominator).max(1)).max(1);
                    let c = self.combatant_mut(user);
                    let healed = c.heal(amount);
                    let hp = c.hp();
                    events.push(BattleEvent::Healed {
                        pos: user,
                        amount: healed,
                        hp,
                    });
                }
                MoveEffect::Recoil {
                    numerator,
                    denominator,
                } if damage > 0 => {
                    if self
                        .combatant(user)
                        .ability(|a| matches!(a, AbilityEffect::RockHead))
                    {
                        continue;
                    }
                    let amount =
                        (damage * u32::from(*numerator) / u32::from(*denominator).max(1)).max(1);
                    self.recoil(user, amount, events);
                }
                MoveEffect::WeatherHeal => {
                    let (n, d) = self.profile.weather_heal(self.weather.map(|(w, _)| w));
                    let c = self.combatant_mut(user);
                    let healed = c.heal(u32::from(c.max_hp()) * n / d);
                    let hp = c.hp();
                    events.push(BattleEvent::Healed {
                        pos: user,
                        amount: healed,
                        hp,
                    });
                }
                MoveEffect::Heal {
                    numerator,
                    denominator,
                } => {
                    let c = self.combatant_mut(user);
                    let amount = u32::from(c.max_hp()) * u32::from(*numerator)
                        / u32::from(*denominator).max(1);
                    let healed = c.heal(amount);
                    let hp = c.hp();
                    events.push(BattleEvent::Healed {
                        pos: user,
                        amount: healed,
                        hp,
                    });
                }
                MoveEffect::SetScreen { screen } => {
                    let turns = self.profile.screen_turns(*screen);
                    let s = &mut self.sides[user.side as usize];
                    if s.has_screen(*screen) {
                        events.push(BattleEvent::NoTarget { pos: user });
                    } else {
                        s.screens.push(ActiveScreen {
                            screen: *screen,
                            turns,
                            owner: user.slot,
                        });
                        events.push(BattleEvent::ScreenUp {
                            side: user.side,
                            screen: *screen,
                        });
                    }
                }
                MoveEffect::SetHazard { hazard } => {
                    let max = self.profile.hazard_layers(*hazard);
                    let side = 1 - user.side;
                    let s = &mut self.sides[usize::from(side)];
                    let layers = s.hazard(*hazard);
                    if layers >= max {
                        events.push(BattleEvent::NoTarget { pos: user });
                    } else {
                        s.hazards.retain(|(h, _)| h != hazard);
                        s.hazards.push((*hazard, layers + 1));
                        events.push(BattleEvent::HazardSet {
                            side,
                            hazard: *hazard,
                            layers: layers + 1,
                        });
                    }
                }
                MoveEffect::SetWeather { weather } => {
                    let started = self.set_weather(*weather, Some(5), events);
                    if !started {
                        events.push(BattleEvent::NoTarget { pos: user });
                    }
                }
                _ => {}
            }
        }
    }

    fn contact_abilities(
        &mut self,
        attacker: Position,
        holder: Position,
        events: &mut Vec<BattleEvent>,
    ) {
        let effects: Vec<(NonVolatileStatus, u8)> = self
            .combatant(holder)
            .ability_effects
            .iter()
            .filter_map(|e| match e {
                AbilityEffect::ContactStatus { status, chance } => Some((*status, *chance)),
                _ => None,
            })
            .collect();
        for (status, chance) in effects {
            if self.combatant(attacker).is_fainted()
                || self.combatant(attacker).creature.status.is_some()
            {
                return;
            }
            if self.rng.percent(u32::from(chance)) {
                self.announce_ability(holder, events);
                self.inflict(attacker, status, events);
            }
        }
    }

    /// Consumable held items triggered by low HP.
    fn pinch_items(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        let c = self.combatant(pos);
        if c.is_fainted() || u32::from(c.hp()) * 2 > u32::from(c.max_hp()) {
            return;
        }
        let heal = c.held_effects.iter().find_map(|h| match h {
            HeldEffect::PinchHeal {
                amount,
                denominator,
            } => Some(match (amount, denominator) {
                (_, Some(d)) => u32::from(c.max_hp()) / u32::from((*d).max(1)),
                (Some(a), None) => u32::from(*a),
                (None, None) => 0,
            }),
            _ => None,
        });
        let Some(amount) = heal else { return };
        let c = self.combatant_mut(pos);
        let Some(item) = c.consume_item() else { return };
        let healed = c.heal(amount.max(1));
        let hp = c.hp();
        events.push(BattleEvent::HeldItemActivated { pos, item });
        events.push(BattleEvent::Healed {
            pos,
            amount: healed,
            hp,
        });
    }

    fn recoil(&mut self, pos: Position, amount: u32, events: &mut Vec<BattleEvent>) {
        let c = self.combatant_mut(pos);
        let dealt = c.damage(amount);
        let hp = c.hp();
        events.push(BattleEvent::Recoil {
            pos,
            amount: dealt,
            hp,
        });
    }

    /// Mist on the target's side blocks stat drops caused by `source`
    /// from the other side (concept §8.4).
    /// The target's ability keeps `stat` from being lowered by `source`.
    fn keeps_stat(&self, source: Position, target: Position, stat: BattleStat) -> bool {
        source != target
            && self.combatant(target).ability(|a| {
                matches!(a, AbilityEffect::KeepStats { stats } if stats.is_empty() || stats.contains(&stat))
            })
    }

    fn misted(&self, source: Position, target: Position) -> bool {
        source.side != target.side && self.side(target.side).has_screen(Screen::Mist)
    }

    fn change_stage(
        &mut self,
        pos: Position,
        stat: BattleStat,
        delta: i8,
        events: &mut Vec<BattleEvent>,
    ) {
        let c = self.combatant_mut(pos);
        let old = c.stages[stat.index()];
        let new = (old + delta).clamp(-6, 6);
        if new == old {
            events.push(BattleEvent::StageUnchanged { pos, stat });
        } else {
            c.stages[stat.index()] = new;
            events.push(BattleEvent::StageChanged {
                pos,
                stat,
                delta: new - old,
                stage: new,
            });
        }
    }

    /// Applies a non-volatile status if allowed. Returns whether it stuck.
    fn inflict(
        &mut self,
        pos: Position,
        status: NonVolatileStatus,
        events: &mut Vec<BattleEvent>,
    ) -> bool {
        use NonVolatileStatus::*;
        let g = self.profile.gen_no();
        let electric_immune = self.profile.electric_paralysis_immunity();
        let (lo, hi) = self.profile.sleep_turns();
        let sleep = self.rng.range_inclusive(lo, hi) as u8;
        let c = self.combatant_mut(pos);
        if c.creature.status.is_some() || c.is_fainted() {
            return false;
        }
        let has = |t: Type| c.types.contains(&t);
        let immune = match status {
            Burn => has(Type::Fire),
            Freeze => has(Type::Ice),
            Poison | BadPoison => has(Type::Poison) || (g >= 2 && has(Type::Steel)),
            Paralysis => electric_immune && has(Type::Electric),
            Sleep => false,
        };
        let ability_immune = c.ability(|a| {
            matches!(a, AbilityEffect::StatusImmunity { status: s }
                if *s == status || (*s == Poison && status == BadPoison))
        });
        if immune || ability_immune {
            return false;
        }
        c.creature.status = Some(status);
        if status == Sleep {
            c.sleep_turns = sleep;
        }
        if status == BadPoison {
            c.toxic_counter = 1;
        }
        events.push(BattleEvent::StatusApplied { pos, status });
        // Status-curing berries act immediately.
        let cures = c.held(|h| {
            matches!(h, HeldEffect::StatusBerry { status: s } if s.is_none_or(|s| s == status
                || (s == Poison && status == BadPoison)))
        });
        if cures && let Some(item) = c.consume_item() {
            c.creature.status = None;
            events.push(BattleEvent::HeldItemActivated { pos, item });
            events.push(BattleEvent::StatusCured { pos, status });
        }
        true
    }

    // ----------------------------------------------------------------
    // End of turn, fainting, experience
    // ----------------------------------------------------------------

    fn end_of_turn(&mut self, dex: &dyn Dex, events: &mut Vec<BattleEvent>) {
        // Screen countdown.
        for side in 0..2u8 {
            let s = &mut self.sides[usize::from(side)];
            let mut ended = Vec::new();
            for sc in &mut s.screens {
                if let Some(t) = sc.turns.as_mut() {
                    *t = t.saturating_sub(1);
                    if *t == 0 {
                        ended.push(sc.screen);
                    }
                }
            }
            s.screens.retain(|sc| sc.turns != Some(0));
            for screen in ended {
                events.push(BattleEvent::ScreenDown { side, screen });
            }
        }
        // Weather countdown.
        if let Some((w, Some(turns))) = self.weather {
            if turns <= 1 {
                self.weather = None;
                events.push(BattleEvent::WeatherEnded { weather: w });
            } else {
                self.weather = Some((w, Some(turns - 1)));
            }
        }
        let den = self.profile.residual_denominator();
        let order = self.live_positions();
        let order = self.by_speed(order);
        for pos in order {
            if self.is_over() {
                return;
            }
            self.combatant_mut(pos).flinched = false;
            // Weather damage.
            if let Some((w @ (Weather::Sandstorm | Weather::Hail), _)) = self.weather {
                let c = self.combatant(pos);
                let immune_types: &[Type] = if w == Weather::Sandstorm {
                    &[Type::Rock, Type::Ground, Type::Steel]
                } else {
                    &[Type::Ice]
                };
                let immune = c.types.iter().any(|t| immune_types.contains(t)) || c.ability(|a| {
                    matches!(a, AbilityEffect::WeatherImmunity)
                        || matches!(a, AbilityEffect::WeatherHeal { weather, .. } if *weather == w)
                });
                if !immune && !c.is_fainted() {
                    let amount = (u32::from(c.max_hp()) / 16).max(1);
                    let c = self.combatant_mut(pos);
                    let dealt = c.damage(amount);
                    let hp = c.hp();
                    events.push(BattleEvent::WeatherDamage {
                        pos,
                        weather: w,
                        amount: dealt,
                        hp,
                    });
                }
            }
            // Weather healing abilities.
            if let Some((w, _)) = self.weather {
                let c = self.combatant(pos);
                let den = c.ability_effects.iter().find_map(|a| match a {
                    AbilityEffect::WeatherHeal {
                        weather,
                        denominator,
                    } if *weather == w => Some(*denominator),
                    _ => None,
                });
                if let Some(d) = den
                    && !c.is_fainted()
                    && c.hp() < c.max_hp()
                {
                    self.announce_ability(pos, events);
                    let c = self.combatant_mut(pos);
                    let healed = c.heal((u32::from(c.max_hp()) / u32::from(d.max(1))).max(1));
                    let hp = c.hp();
                    events.push(BattleEvent::Healed {
                        pos,
                        amount: healed,
                        hp,
                    });
                }
            }
            // Leftovers-style healing.
            let c = self.combatant(pos);
            let leftovers = c.held_effects.iter().find_map(|h| match h {
                HeldEffect::Leftovers { denominator } => Some(*denominator),
                _ => None,
            });
            if let Some(d) = leftovers
                && !c.is_fainted()
                && c.hp() < c.max_hp()
            {
                let item = c.creature.held_item.clone();
                let c = self.combatant_mut(pos);
                let healed = c.heal((u32::from(c.max_hp()) / u32::from(d.max(1))).max(1));
                let hp = c.hp();
                if let Some(item) = item {
                    events.push(BattleEvent::HeldItemActivated { pos, item });
                }
                events.push(BattleEvent::Healed {
                    pos,
                    amount: healed,
                    hp,
                });
            }
            // Status residual damage.
            let c = self.combatant_mut(pos);
            if !c.is_fainted() {
                let max = u32::from(c.max_hp());
                let amount = match c.creature.status {
                    Some(NonVolatileStatus::Burn | NonVolatileStatus::Poison) => Some(max / den),
                    Some(NonVolatileStatus::BadPoison) => {
                        let n = u32::from(c.toxic_counter.max(1));
                        c.toxic_counter = c.toxic_counter.saturating_add(1).min(15);
                        Some(max * n / 16)
                    }
                    _ => None,
                };
                if let (Some(amount), Some(status)) = (amount, c.creature.status) {
                    let dealt = c.damage(amount.max(1));
                    let hp = c.hp();
                    events.push(BattleEvent::ResidualDamage {
                        pos,
                        status,
                        amount: dealt,
                        hp,
                    });
                }
            }
            self.seed_and_trap(pos, events);
            if !self.combatant(pos).is_fainted() {
                self.move_block_countdown(pos, events);
            }
            self.pinch_items(pos, events);
            self.check_faint(dex, pos, events);
        }
    }

    /// Disables a move of `pos`: a random one with PP in Gen 1, the last
    /// one used from Gen 2. Returns `false` if it failed.
    fn disable(&mut self, pos: Position, events: &mut Vec<BattleEvent>) -> bool {
        let c = self.combatant(pos);
        if c.disabled.is_some() {
            return false;
        }
        let slot = if self.profile.disable_random_move() {
            let with_pp: Vec<u8> = (0..c.creature.moves.len() as u8)
                .filter(|&i| c.creature.moves[usize::from(i)].pp > 0)
                .collect();
            if with_pp.is_empty() {
                return false;
            }
            let i = self.rng.below(with_pp.len() as u32) as usize;
            with_pp[i]
        } else {
            match c.last_move {
                Some(s)
                    if c.creature
                        .moves
                        .get(usize::from(s))
                        .is_some_and(|m| m.pp > 0) =>
                {
                    s
                }
                _ => return false,
            }
        };
        let (min, max) = self.profile.disable_turns();
        let turns = self.rng.range_inclusive(min, max) as u8;
        let c = self.combatant_mut(pos);
        c.disabled = Some((slot, turns));
        let move_id = c.creature.moves[usize::from(slot)].id.clone();
        events.push(BattleEvent::Disabled { pos, move_id });
        true
    }

    /// Curse (Gen 2+): ghost users pay half their max HP and curse a
    /// foe; others raise Attack and Defense and lower Speed.
    fn curse(
        &mut self,
        dex: &dyn Dex,
        user: Position,
        target: Position,
        events: &mut Vec<BattleEvent>,
    ) {
        if !self.combatant(user).types.contains(&Type::Ghost) {
            self.change_stage(user, BattleStat::Attack, 1, events);
            self.change_stage(user, BattleStat::Defense, 1, events);
            self.change_stage(user, BattleStat::Speed, -1, events);
            return;
        }
        let victim = if target == user {
            self.adjacent_opponents(user).first().copied()
        } else {
            Some(target)
        };
        let Some(victim) = victim.filter(|v| !self.combatant(*v).cursed) else {
            events.push(BattleEvent::StatusFailed { pos: target });
            return;
        };
        let c = self.combatant_mut(user);
        let paid = c.damage((u32::from(c.max_hp()) / 2).max(1));
        let hp = c.hp();
        self.combatant_mut(victim).cursed = true;
        events.push(BattleEvent::CurseLaid {
            pos: user,
            target: victim,
            amount: paid,
            hp,
        });
        self.check_faint(dex, user, events);
    }

    /// End-of-turn countdown of disable and taunt.
    fn move_block_countdown(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        let c = self.combatant_mut(pos);
        if let Some((slot, turns)) = c.disabled {
            if turns <= 1 {
                c.disabled = None;
                events.push(BattleEvent::DisableEnded { pos });
            } else {
                c.disabled = Some((slot, turns - 1));
            }
        }
        let c = self.combatant_mut(pos);
        if let Some((turns, slots)) = c.taunt.take() {
            if turns <= 1 {
                events.push(BattleEvent::TauntEnded { pos });
            } else {
                c.taunt = Some((turns - 1, slots));
            }
        }
    }

    /// End-of-turn leech seed and partial trap damage.
    fn seed_and_trap(&mut self, pos: Position, events: &mut Vec<BattleEvent>) {
        if self.combatant(pos).is_fainted() {
            return;
        }
        let c = self.combatant_mut(pos);
        if c.rooted && c.hp() < c.max_hp() {
            let healed = c.heal((u32::from(c.max_hp()) / 16).max(1));
            let hp = c.hp();
            events.push(BattleEvent::RootHeal {
                pos,
                amount: healed,
                hp,
            });
        }
        if let Some(to) = self.combatant(pos).seeded_by {
            let den = self.profile.residual_denominator();
            let c = self.combatant_mut(pos);
            let dealt = c.damage((u32::from(c.max_hp()) / den).max(1));
            let hp = c.hp();
            events.push(BattleEvent::SeedDrain {
                pos,
                amount: dealt,
                hp,
            });
            let receiver_alive = usize::from(to.slot) < self.side(to.side).active.len()
                && !self.combatant(to).is_fainted();
            if receiver_alive && self.combatant(to).hp() < self.combatant(to).max_hp() {
                let r = self.combatant_mut(to);
                let healed = r.heal(u32::from(dealt));
                let hp = r.hp();
                events.push(BattleEvent::Healed {
                    pos: to,
                    amount: healed,
                    hp,
                });
            }
        }
        if self.combatant(pos).is_fainted() {
            return;
        }
        if self.combatant(pos).cursed {
            let c = self.combatant_mut(pos);
            let dealt = c.damage((u32::from(c.max_hp()) / 4).max(1));
            let hp = c.hp();
            events.push(BattleEvent::CurseDamage {
                pos,
                amount: dealt,
                hp,
            });
            if c.is_fainted() {
                return;
            }
        }
        if let Some((by, turns)) = self.combatant(pos).trapped {
            let den = self.profile.trap_denominator();
            let c = self.combatant_mut(pos);
            let dealt = c.damage((u32::from(c.max_hp()) / den).max(1));
            let hp = c.hp();
            events.push(BattleEvent::TrapDamage {
                pos,
                amount: dealt,
                hp,
            });
            if turns <= 1 {
                c.trapped = None;
                events.push(BattleEvent::TrapEnded { pos });
            } else {
                c.trapped = Some((by, turns - 1));
            }
        }
    }

    fn check_faint(&mut self, dex: &dyn Dex, pos: Position, events: &mut Vec<BattleEvent>) {
        self.check_faint_opt(Some(dex), pos, events);
    }

    /// Handles a faint; experience is only awarded with a `dex`.
    fn check_faint_opt(
        &mut self,
        dex: Option<&dyn Dex>,
        pos: Position,
        events: &mut Vec<BattleEvent>,
    ) {
        if self.is_over() || !self.combatant(pos).is_fainted() {
            return;
        }
        let side = pos.side as usize;
        if self.sides[side].pending[usize::from(pos.slot)] {
            return;
        }
        let party = self.sides[side].active[usize::from(pos.slot)] as u8;
        // Avoid duplicate faint events for the same creature.
        if events.iter().any(|e| {
            matches!(e, BattleEvent::Fainted { pos: fp, party: fpa }
                if fp.side == pos.side && *fpa == party)
        }) {
            return;
        }
        events.push(BattleEvent::Fainted { pos, party });
        if self.sides[side].gains_experience {
            // The player's creature loses friendship (Gen 2+).
            let profile = self.profile.clone();
            let c = self.combatant_mut(pos);
            c.creature.friendship = friendship_on_faint(&profile, c.creature.friendship);
        }
        if let Some(dex) = dex {
            self.award_experience(dex, 1 - pos.side, pos, events);
        }
        let s = &self.sides[side];
        if s.all_fainted() {
            self.finish(
                Outcome::Won {
                    winner: 1 - pos.side,
                },
                events,
            );
            return;
        }
        // A slot needs a replacement if there is a reserve that is not
        // already promised to another pending slot.
        let promised = s.pending.iter().filter(|p| **p).count();
        if s.reserves().len() > promised {
            self.sides[side].pending[usize::from(pos.slot)] = true;
        }
    }

    fn award_experience(
        &mut self,
        dex: &dyn Dex,
        receiver: SideId,
        fainted: Position,
        events: &mut Vec<BattleEvent>,
    ) {
        if !self.sides[receiver as usize].gains_experience {
            return;
        }
        let foe = self.combatant(fainted);
        let Some(foe_def) = dex.species(&foe.creature.species) else {
            return;
        };
        let foe_level = foe.creature.level;
        let base_exp = foe_def.base_exp;
        let trainer = self.kind == BattleKind::Trainer;
        let profile = self.profile.clone();

        let side = &mut self.sides[receiver as usize];
        let owner = side.trainer_id;
        let participants: Vec<usize> = side
            .party
            .iter()
            .enumerate()
            .filter(|(_, c)| c.participated && !c.is_fainted())
            .map(|(i, _)| i)
            .collect();
        let count = participants.len().max(1) as u8;
        for idx in participants {
            let c = &mut side.party[idx];
            if c.creature.level >= 100 {
                continue;
            }
            let Some(def) = dex.species(&c.creature.species) else {
                continue;
            };
            let amount = exp_yield(
                &profile,
                base_exp,
                foe_level,
                c.creature.level,
                trainer,
                count,
            );
            let traded = owner.is_some_and(|id| id != c.creature.origin.trainer_id);
            let held_percent = c
                .held_effects
                .iter()
                .map(|h| match h {
                    HeldEffect::ExpBoost { percent } => *percent,
                    _ => 0,
                })
                .max()
                .unwrap_or(0);
            let amount = apply_exp_bonus(
                &profile,
                amount,
                ExpBonus {
                    traded,
                    international: traded && c.creature.origin.language.is_some(),
                    held_percent,
                },
            );
            c.creature.experience = c.creature.experience.saturating_add(amount);
            events.push(BattleEvent::ExperienceGained {
                side: receiver,
                party: idx as u8,
                amount,
            });
            while c.creature.level < 100
                && c.creature.experience >= exp_for_level(def.growth_rate, c.creature.level + 1)
            {
                c.creature.level += 1;
                let before = c.creature.friendship;
                let gain = i16::from(friendship_on_level_up(&profile, before)) - i16::from(before);
                gain_friendship(&profile, dex, &mut c.creature, gain);
                let old_max = c.stats.hp;
                if let Some(stats) = creature_stats(&profile, dex, &c.creature) {
                    c.stats = stats;
                }
                c.creature.current_hp += c.stats.hp.saturating_sub(old_max);
                events.push(BattleEvent::LevelUp {
                    side: receiver,
                    party: idx as u8,
                    level: c.creature.level,
                });
                for (lv, mv) in &def.learnset {
                    if *lv != c.creature.level || c.creature.moves.iter().any(|m| &m.id == mv) {
                        continue;
                    }
                    let Some(md) = dex.move_def(mv) else { continue };
                    if c.creature.moves.len() < 4 {
                        c.creature.moves.push(MoveSlot {
                            id: mv.clone(),
                            pp: md.pp,
                            max_pp: md.pp,
                        });
                        events.push(BattleEvent::MoveLearned {
                            side: receiver,
                            party: idx as u8,
                            move_id: mv.clone(),
                        });
                    } else {
                        events.push(BattleEvent::MoveNotLearned {
                            side: receiver,
                            party: idx as u8,
                            move_id: mv.clone(),
                        });
                    }
                }
            }
        }
        // Participation is reset once experience for this foe is shared;
        // creatures still on the field keep participating.
        for c in &mut side.party {
            c.participated = false;
        }
        let actives = side.active.clone();
        for a in actives {
            if !side.party[a].is_fainted() {
                side.party[a].participated = true;
            }
        }
    }

    /// Forces `target` off the field (concept §8.3, forced switch).
    fn force_switch(
        &mut self,
        dex: &dyn Dex,
        target: Position,
        is_status_move: bool,
        events: &mut Vec<BattleEvent>,
    ) {
        if self.combatant(target).rooted
            || self
                .combatant(target)
                .ability(|a| matches!(a, AbilityEffect::Anchored))
        {
            if is_status_move {
                events.push(BattleEvent::Anchored { pos: target });
            }
            return;
        }
        let single = self.side(target.side).active.len() == 1;
        if self.kind == BattleKind::Wild {
            if single {
                events.push(BattleEvent::ForcedOut { pos: target });
                self.finish(Outcome::Fled { side: target.side }, events);
            } else if is_status_move {
                events.push(BattleEvent::StatusFailed { pos: target });
            }
            return;
        }
        let reserves = self.side(target.side).reserves();
        if !self.profile.force_switch_in_trainer_battles() || reserves.is_empty() {
            if is_status_move {
                events.push(BattleEvent::StatusFailed { pos: target });
            }
            return;
        }
        let party = reserves[self.rng.below(reserves.len() as u32) as usize];
        events.push(BattleEvent::ForcedOut { pos: target });
        self.switch_in(target, party, events);
        self.on_entry(target, events);
        self.check_faint(dex, target, events);
    }

    fn finish(&mut self, outcome: Outcome, events: &mut Vec<BattleEvent>) {
        self.outcome = Some(outcome);
        events.push(BattleEvent::BattleEnded { outcome });
    }
}

fn struggle() -> MoveDef {
    MoveDef {
        id: ContentId::new("monforge:struggle").expect("valid id"),
        name: "move.struggle".into(),
        ty: Type::Normal,
        category: MoveCategory::Physical,
        power: 50,
        accuracy: None,
        pp: 1,
        priority: 0,
        target: MoveTarget::Opponent,
        makes_contact: true,
        sound: false,
        effects: Vec::new(),
        field: None,
    }
}
