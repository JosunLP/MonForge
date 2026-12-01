use crate::BattleEvent;
use monforge_domain::{
    BattleStat, ContentId, Creature, Dex, MoveCategory, MoveDef, MoveEffect, MoveSlot, MoveTarget,
    NonVolatileStatus, StatBlock, Type,
};
use monforge_rules::{
    Effectiveness, Rng, RuleProfile,
    damage::{DamageInput, WeatherModifier, calc_damage},
    evolution::creature_stats,
    experience::{exp_for_level, exp_yield},
    stats::{accuracy_stage, apply_stage},
    typechart::effectiveness,
};
use serde::{Deserialize, Serialize};

/// Index of a battle side: 0 is the player, 1 the opponent.
pub type SideId = u8;
pub const SIDES: [SideId; 2] = [0, 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleKind {
    Wild,
    Trainer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Outcome {
    Won { winner: SideId },
    Fled { side: SideId },
}

/// A player choice for one turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    Move {
        slot: u8,
    },
    /// Only legal when no move has PP left.
    Struggle,
    Switch {
        party: u8,
    },
    Run,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("the battle is already over")]
    BattleOver,
    #[error("side {0} must first send in a replacement")]
    ReplacementPending(SideId),
    #[error("no replacement is required for side {0}")]
    NoReplacementNeeded(SideId),
    #[error("move slot {0} does not exist")]
    NoSuchMove(u8),
    #[error("move slot {0} has no PP left")]
    NoPp(u8),
    #[error("struggle is only possible when no move has PP left")]
    StruggleNotAllowed,
    #[error("party member {0} cannot be switched in")]
    InvalidSwitch(u8),
    #[error("fleeing is not possible here")]
    CannotRun,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BattleError {
    #[error("side {0} has no creature able to battle")]
    EmptyParty(SideId),
    #[error("unknown species `{0}`")]
    UnknownSpecies(ContentId),
    #[error("unknown move `{0}`")]
    UnknownMove(ContentId),
    #[error("a wild battle requires exactly one wild creature")]
    InvalidWildSide,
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
            creature,
        })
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

    fn reset_volatile(&mut self) {
        self.stages = [0; 7];
        self.flinched = false;
        if self.creature.status == Some(NonVolatileStatus::BadPoison) {
            self.toxic_counter = 1;
        }
    }

    fn effective_speed(&self, profile: &RuleProfile) -> u32 {
        let mut s = apply_stage(u32::from(self.stats.speed), self.stage(BattleStat::Speed));
        if self.creature.status == Some(NonVolatileStatus::Paralysis) {
            s /= 4;
        }
        let _ = profile;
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
    pub active: usize,
    pub needs_replacement: bool,
    pub gains_experience: bool,
}

impl Side {
    pub fn active(&self) -> &Combatant {
        &self.party[self.active]
    }
    fn active_mut(&mut self) -> &mut Combatant {
        &mut self.party[self.active]
    }
    pub fn has_reserves(&self) -> bool {
        self.party
            .iter()
            .enumerate()
            .any(|(i, c)| i != self.active && !c.is_fainted())
    }
    fn all_fainted(&self) -> bool {
        self.party.iter().all(Combatant::is_fainted)
    }
}

/// A serialisable single battle. Store it in save data to resume offline
/// battles exactly (concept §13.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub profile: RuleProfile,
    pub kind: BattleKind,
    pub sides: [Side; 2],
    pub turn: u32,
    pub outcome: Option<Outcome>,
    rng: Rng,
    escape_attempts: u32,
    acted: [bool; 2],
}

impl Battle {
    /// Creates a battle and returns the initial switch-in events. Side 0
    /// is the player and receives experience.
    pub fn new(
        profile: RuleProfile,
        dex: &dyn Dex,
        kind: BattleKind,
        sides: [(String, Vec<Creature>); 2],
        seed: u64,
    ) -> Result<(Self, Vec<BattleEvent>), BattleError> {
        let [(n0, p0), (n1, p1)] = sides;
        if kind == BattleKind::Wild && p1.len() != 1 {
            return Err(BattleError::InvalidWildSide);
        }
        let build = |id: SideId, name: String, party: Vec<Creature>| -> Result<Side, BattleError> {
            let party = party
                .into_iter()
                .map(|c| Combatant::new(&profile, dex, c))
                .collect::<Result<Vec<_>, _>>()?;
            let active = party
                .iter()
                .position(|c| !c.is_fainted())
                .ok_or(BattleError::EmptyParty(id))?;
            Ok(Side {
                name,
                party,
                active,
                needs_replacement: false,
                gains_experience: id == 0,
            })
        };
        let sides = [build(0, n0, p0)?, build(1, n1, p1)?];
        let mut battle = Battle {
            profile,
            kind,
            sides,
            turn: 0,
            outcome: None,
            rng: Rng::from_seed(seed),
            escape_attempts: 0,
            acted: [false; 2],
        };
        let mut events = Vec::new();
        for side in SIDES {
            battle.switch_in(side, battle.sides[side as usize].active, &mut events);
        }
        Ok((battle, events))
    }

    pub fn side(&self, side: SideId) -> &Side {
        &self.sides[side as usize]
    }

    pub fn active(&self, side: SideId) -> &Combatant {
        self.side(side).active()
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn needs_replacement(&self, side: SideId) -> bool {
        self.side(side).needs_replacement
    }

    /// Returns the parties with their updated HP, PP, status and experience.
    pub fn into_parties(self) -> [Vec<Creature>; 2] {
        self.sides
            .map(|s| s.party.into_iter().map(|c| c.creature).collect())
    }

    /// All currently legal actions for a side.
    pub fn legal_actions(&self, side: SideId) -> Vec<Action> {
        if self.is_over() || self.needs_replacement(side) {
            return Vec::new();
        }
        let s = self.side(side);
        let mut out: Vec<Action> = s
            .active()
            .creature
            .moves
            .iter()
            .enumerate()
            .filter(|(_, m)| m.pp > 0)
            .map(|(i, _)| Action::Move { slot: i as u8 })
            .collect();
        if out.is_empty() {
            out.push(Action::Struggle);
        }
        for (i, c) in s.party.iter().enumerate() {
            if i != s.active && !c.is_fainted() {
                out.push(Action::Switch { party: i as u8 });
            }
        }
        if self.can_run(side) {
            out.push(Action::Run);
        }
        out
    }

    fn can_run(&self, side: SideId) -> bool {
        self.kind == BattleKind::Wild && side == 0
    }

    pub fn validate(&self, side: SideId, action: &Action) -> Result<(), ActionError> {
        if self.is_over() {
            return Err(ActionError::BattleOver);
        }
        if self.needs_replacement(side) {
            return Err(ActionError::ReplacementPending(side));
        }
        let s = self.side(side);
        let moves = &s.active().creature.moves;
        match *action {
            Action::Move { slot } => match moves.get(usize::from(slot)) {
                None => Err(ActionError::NoSuchMove(slot)),
                Some(m) if m.pp == 0 => Err(ActionError::NoPp(slot)),
                Some(_) => Ok(()),
            },
            Action::Struggle => {
                if moves.iter().any(|m| m.pp > 0) {
                    Err(ActionError::StruggleNotAllowed)
                } else {
                    Ok(())
                }
            }
            Action::Switch { party } => self.validate_switch(side, party),
            Action::Run => {
                if self.can_run(side) {
                    Ok(())
                } else {
                    Err(ActionError::CannotRun)
                }
            }
        }
    }

    fn validate_switch(&self, side: SideId, party: u8) -> Result<(), ActionError> {
        let s = self.side(side);
        match s.party.get(usize::from(party)) {
            Some(c) if usize::from(party) != s.active && !c.is_fainted() => Ok(()),
            _ => Err(ActionError::InvalidSwitch(party)),
        }
    }

    /// Sends in a replacement after the active creature fainted.
    pub fn replace(&mut self, side: SideId, party: u8) -> Result<Vec<BattleEvent>, ActionError> {
        if self.is_over() {
            return Err(ActionError::BattleOver);
        }
        if !self.needs_replacement(side) {
            return Err(ActionError::NoReplacementNeeded(side));
        }
        self.validate_switch(side, party)?;
        let mut events = Vec::new();
        self.sides[side as usize].needs_replacement = false;
        self.switch_in(side, usize::from(party), &mut events);
        Ok(events)
    }

    /// Resolves one full turn.
    pub fn play_turn(
        &mut self,
        dex: &dyn Dex,
        actions: [Action; 2],
    ) -> Result<Vec<BattleEvent>, ActionError> {
        for side in SIDES {
            self.validate(side, &actions[side as usize])?;
        }
        self.turn += 1;
        self.acted = [false; 2];
        let mut events = vec![BattleEvent::TurnStarted { turn: self.turn }];

        for side in self.order(dex, &actions) {
            if self.is_over() {
                break;
            }
            self.acted[side as usize] = true;
            match actions[side as usize] {
                Action::Run => self.try_run(side, &mut events),
                Action::Switch { party } => {
                    self.switch_in(side, usize::from(party), &mut events);
                }
                Action::Move { slot } => self.use_move(dex, side, Some(slot), &mut events),
                Action::Struggle => self.use_move(dex, side, None, &mut events),
            }
        }
        if !self.is_over() {
            self.end_of_turn(dex, &mut events);
        }
        Ok(events)
    }

    // ----------------------------------------------------------------
    // Turn order
    // ----------------------------------------------------------------

    fn order(&mut self, dex: &dyn Dex, actions: &[Action; 2]) -> [SideId; 2] {
        let key = |b: &Battle, side: SideId| -> (i32, i32, u32) {
            let c = b.active(side);
            let speed = c.effective_speed(&b.profile);
            match actions[side as usize] {
                Action::Run => (3, 0, speed),
                Action::Switch { .. } => (2, 0, speed),
                Action::Struggle => (0, 0, speed),
                Action::Move { slot } => {
                    let prio = c
                        .creature
                        .moves
                        .get(usize::from(slot))
                        .and_then(|m| dex.move_def(&m.id))
                        .map_or(0, |m| i32::from(m.priority));
                    (0, prio, speed)
                }
            }
        };
        let (a, b) = (key(self, 0), key(self, 1));
        let first = match a.cmp(&b) {
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Equal => self.rng.below(2) as SideId,
        };
        [first, 1 - first]
    }

    // ----------------------------------------------------------------
    // Actions
    // ----------------------------------------------------------------

    fn switch_in(&mut self, side: SideId, party: usize, events: &mut Vec<BattleEvent>) {
        let s = &mut self.sides[side as usize];
        s.active_mut().reset_volatile();
        s.active = party;
        let c = s.active_mut();
        c.reset_volatile();
        c.participated = true;
        events.push(BattleEvent::SwitchedIn {
            side,
            party: party as u8,
            species: c.creature.species.clone(),
            hp: c.hp(),
            max_hp: c.max_hp(),
        });
        // Every opposing creature that faces this one participates.
        let other = &mut self.sides[1 - side as usize];
        other.active_mut().participated = true;
    }

    fn try_run(&mut self, side: SideId, events: &mut Vec<BattleEvent>) {
        self.escape_attempts += 1;
        let own = self.active(side).effective_speed(&self.profile);
        let foe = self.active(1 - side).effective_speed(&self.profile).max(1);
        let escaped = own >= foe || {
            let f = (own * 128 / foe + 30 * self.escape_attempts) % 256;
            self.rng.below(256) < f
        };
        if escaped {
            self.finish(Outcome::Fled { side }, events);
        } else {
            events.push(BattleEvent::FleeFailed { side });
        }
    }

    /// Checks sleep, freeze, flinch and paralysis. Returns `false` if the
    /// creature cannot act this turn.
    fn can_act(&mut self, side: SideId, events: &mut Vec<BattleEvent>) -> bool {
        let thaw = self.profile.thaw_percent();
        let gen1 = self.profile.gen_no() == 1;
        let roll_thaw = self.rng.percent(thaw);
        let roll_para = self.rng.below(4) == 0;
        let c = self.sides[side as usize].active_mut();
        match c.creature.status {
            Some(NonVolatileStatus::Sleep) => {
                c.sleep_turns = c.sleep_turns.saturating_sub(1);
                if c.sleep_turns == 0 {
                    c.creature.status = None;
                    events.push(BattleEvent::WokeUp { side });
                    if gen1 {
                        return false;
                    }
                } else {
                    events.push(BattleEvent::FastAsleep { side });
                    return false;
                }
            }
            Some(NonVolatileStatus::Freeze) => {
                if roll_thaw {
                    c.creature.status = None;
                    events.push(BattleEvent::Thawed { side });
                } else {
                    events.push(BattleEvent::FrozenSolid { side });
                    return false;
                }
            }
            _ => {}
        }
        if c.flinched {
            c.flinched = false;
            events.push(BattleEvent::Flinched { side });
            return false;
        }
        if c.creature.status == Some(NonVolatileStatus::Paralysis) && roll_para {
            events.push(BattleEvent::FullyParalyzed { side });
            return false;
        }
        true
    }

    fn use_move(
        &mut self,
        dex: &dyn Dex,
        side: SideId,
        slot: Option<u8>,
        events: &mut Vec<BattleEvent>,
    ) {
        if self.active(side).is_fainted() || !self.can_act(side, events) {
            return;
        }
        let mv: MoveDef = match slot {
            Some(slot) => {
                let c = self.sides[side as usize].active_mut();
                let Some(MoveSlot { id, pp, .. }) = c.creature.moves.get_mut(usize::from(slot))
                else {
                    return;
                };
                *pp = pp.saturating_sub(1);
                let Some(def) = dex.move_def(id) else { return };
                events.push(BattleEvent::MoveUsed {
                    side,
                    move_id: def.id.clone(),
                });
                def.clone()
            }
            None => {
                events.push(BattleEvent::Struggled { side });
                struggle()
            }
        };

        let target = match mv.target {
            MoveTarget::User => side,
            MoveTarget::Opponent => 1 - side,
        };
        if target != side {
            if self.active(target).is_fainted() {
                events.push(BattleEvent::NoTarget { side });
                return;
            }
            if !self.accuracy_check(side, target, &mv) {
                events.push(BattleEvent::Missed { side });
                return;
            }
        }

        let mut total = 0u32;
        if mv.category != MoveCategory::Status {
            match self.deal_damage(side, target, &mv, slot.is_none(), events) {
                Some(d) => total = d,
                None => return, // immune
            }
        }
        self.apply_effects(side, target, &mv, total, slot.is_none(), events);
        self.check_faint(dex, target, side, events);
        if target != side {
            self.check_faint(dex, side, target, events);
        }
    }

    fn accuracy_check(&mut self, user: SideId, target: SideId, mv: &MoveDef) -> bool {
        let Some(acc) = mv.accuracy else { return true };
        let stage = self.active(user).stage(BattleStat::Accuracy)
            - self.active(target).stage(BattleStat::Evasion);
        let (n, d) = accuracy_stage(&self.profile, stage);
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

    /// Returns total damage dealt, or `None` if the target is immune.
    fn deal_damage(
        &mut self,
        user: SideId,
        target: SideId,
        mv: &MoveDef,
        typeless: bool,
        events: &mut Vec<BattleEvent>,
    ) -> Option<u32> {
        let eff = if typeless {
            Effectiveness::NEUTRAL
        } else {
            effectiveness(&self.profile, mv.ty, &self.active(target).types)
        };
        if eff.is_immune() {
            events.push(BattleEvent::NoEffect { target });
            return None;
        }
        let hits = self.hit_count(mv);
        let physical = self.is_physical(mv);
        let crit_stage = u8::from(mv.effects.iter().any(|e| matches!(e, MoveEffect::HighCrit)));
        let mut total = 0;
        let mut landed = 0;
        for _ in 0..hits {
            if self.active(target).is_fainted() {
                break;
            }
            let critical = self.roll_crit(user, crit_stage);
            let (a_stat, d_stat, a_stage, d_stage) = if physical {
                (
                    self.active(user).stats.attack,
                    self.active(target).stats.defense,
                    self.active(user).stage(BattleStat::Attack),
                    self.active(target).stage(BattleStat::Defense),
                )
            } else {
                (
                    self.active(user).stats.sp_attack,
                    self.active(target).stats.sp_defense,
                    self.active(user).stage(BattleStat::SpAttack),
                    self.active(target).stage(BattleStat::SpDefense),
                )
            };
            // Critical hits ignore unfavourable stages.
            let (a_stage, d_stage) = if critical {
                (a_stage.max(0), d_stage.min(0))
            } else {
                (a_stage, d_stage)
            };
            let (lo, hi, _) = self.profile.damage_roll();
            let roll = self.rng.range_inclusive(lo, hi);
            let u = self.active(user);
            let input = DamageInput {
                level: u.creature.level,
                power: mv.power,
                attack: apply_stage(u32::from(a_stat), a_stage),
                defense: apply_stage(u32::from(d_stat), d_stage),
                stab: !typeless && u.types.contains(&mv.ty),
                effectiveness: eff,
                critical,
                burned_physical: physical && u.creature.status == Some(NonVolatileStatus::Burn),
                spread: false,
                weather: WeatherModifier::None,
                roll,
            };
            let dmg = calc_damage(&self.profile, &input);
            let t = self.sides[target as usize].active_mut();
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
            let r = self.rng.below(100);
            let table: [u32; 4] = if self.profile.gen_no() >= 5 {
                [35, 70, 85, 100]
            } else {
                [375, 750, 875, 1000].map(|v| v / 10)
            };
            return 2 + table.iter().position(|t| r < *t).unwrap_or(3) as u8;
        }
        self.rng.range_inclusive(u32::from(min), u32::from(max)) as u8
    }

    fn roll_crit(&mut self, user: SideId, stage: u8) -> bool {
        if self.profile.gen_no() == 1 {
            // Gen 1: based on base speed; approximated by current speed / 512.
            let speed = u32::from(self.active(user).stats.speed);
            let chance = if stage > 0 {
                (speed * 8 / 2).min(255)
            } else {
                speed / 2
            };
            return self.rng.below(256) < chance;
        }
        let (n, d) = self.profile.crit_chance(stage);
        self.rng.ratio(n, d)
    }

    fn apply_effects(
        &mut self,
        user: SideId,
        target: SideId,
        mv: &MoveDef,
        damage: u32,
        struggle_move: bool,
        events: &mut Vec<BattleEvent>,
    ) {
        let is_status_move = mv.category == MoveCategory::Status;
        for effect in &mv.effects {
            match effect {
                MoveEffect::StatChange(sc) => {
                    let who = if sc.to_user { user } else { target };
                    if who != user && self.active(who).is_fainted() {
                        continue;
                    }
                    if self.rng.percent(u32::from(sc.chance)) {
                        self.change_stage(who, sc.stat, sc.stages, events);
                    }
                }
                MoveEffect::Status(st) => {
                    if self.active(target).is_fainted() {
                        continue;
                    }
                    if self.rng.percent(u32::from(st.chance)) {
                        let ok = self.inflict(target, st.status, events);
                        if !ok && is_status_move {
                            events.push(BattleEvent::StatusFailed { side: target });
                        }
                    }
                }
                MoveEffect::Drain {
                    numerator,
                    denominator,
                } => {
                    let amount =
                        (damage * u32::from(*numerator) / u32::from(*denominator).max(1)).max(1);
                    if damage > 0 {
                        let c = self.sides[user as usize].active_mut();
                        let healed = c.heal(amount);
                        events.push(BattleEvent::Healed {
                            side: user,
                            amount: healed,
                            hp: c.hp(),
                        });
                    }
                }
                MoveEffect::Recoil {
                    numerator,
                    denominator,
                } => {
                    if damage > 0 {
                        let amount = (damage * u32::from(*numerator)
                            / u32::from(*denominator).max(1))
                        .max(1);
                        self.recoil(user, amount, events);
                    }
                }
                MoveEffect::Heal {
                    numerator,
                    denominator,
                } => {
                    let c = self.sides[user as usize].active_mut();
                    let amount = u32::from(c.max_hp()) * u32::from(*numerator)
                        / u32::from(*denominator).max(1);
                    let healed = c.heal(amount);
                    events.push(BattleEvent::Healed {
                        side: user,
                        amount: healed,
                        hp: c.hp(),
                    });
                }
                MoveEffect::Flinch { chance } => {
                    if !self.acted[target as usize]
                        && !self.active(target).is_fainted()
                        && self.rng.percent(u32::from(*chance))
                    {
                        self.sides[target as usize].active_mut().flinched = true;
                    }
                }
                MoveEffect::MultiHit { .. } | MoveEffect::HighCrit => {}
            }
        }
        if struggle_move && damage > 0 {
            let amount = if self.profile.gen_no() >= 4 {
                u32::from(self.active(user).max_hp()) / 4
            } else {
                damage / 2
            };
            self.recoil(user, amount.max(1), events);
        }
    }

    fn recoil(&mut self, side: SideId, amount: u32, events: &mut Vec<BattleEvent>) {
        let c = self.sides[side as usize].active_mut();
        let dealt = c.damage(amount);
        events.push(BattleEvent::Recoil {
            side,
            amount: dealt,
            hp: c.hp(),
        });
    }

    fn change_stage(
        &mut self,
        side: SideId,
        stat: BattleStat,
        delta: i8,
        events: &mut Vec<BattleEvent>,
    ) {
        let c = self.sides[side as usize].active_mut();
        let old = c.stages[stat.index()];
        let new = (old + delta).clamp(-6, 6);
        if new == old {
            events.push(BattleEvent::StageUnchanged { side, stat });
        } else {
            c.stages[stat.index()] = new;
            events.push(BattleEvent::StageChanged {
                side,
                stat,
                delta: new - old,
                stage: new,
            });
        }
    }

    /// Applies a non-volatile status if allowed. Returns whether it stuck.
    fn inflict(
        &mut self,
        side: SideId,
        status: NonVolatileStatus,
        events: &mut Vec<BattleEvent>,
    ) -> bool {
        use NonVolatileStatus::*;
        let g = self.profile.gen_no();
        let electric_immune = self.profile.electric_paralysis_immunity();
        let (lo, hi) = self.profile.sleep_turns();
        let sleep = self.rng.range_inclusive(lo, hi) as u8;
        let c = self.sides[side as usize].active_mut();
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
        if immune {
            return false;
        }
        c.creature.status = Some(status);
        if status == Sleep {
            c.sleep_turns = sleep;
        }
        if status == BadPoison {
            c.toxic_counter = 1;
        }
        events.push(BattleEvent::StatusApplied { side, status });
        true
    }

    // ----------------------------------------------------------------
    // End of turn, fainting, experience
    // ----------------------------------------------------------------

    fn end_of_turn(&mut self, dex: &dyn Dex, events: &mut Vec<BattleEvent>) {
        let den = self.profile.residual_denominator();
        for side in SIDES {
            let c = self.sides[side as usize].active_mut();
            c.flinched = false;
            if c.is_fainted() {
                continue;
            }
            let max = u32::from(c.max_hp());
            let amount = match c.creature.status {
                Some(NonVolatileStatus::Burn | NonVolatileStatus::Poison) => max / den,
                Some(NonVolatileStatus::BadPoison) => {
                    let n = u32::from(c.toxic_counter.max(1));
                    c.toxic_counter = c.toxic_counter.saturating_add(1).min(15);
                    max * n / 16
                }
                _ => continue,
            };
            let status = c.creature.status.unwrap_or(NonVolatileStatus::Poison);
            let dealt = c.damage(amount.max(1));
            events.push(BattleEvent::ResidualDamage {
                side,
                status,
                amount: dealt,
                hp: c.hp(),
            });
            self.check_faint(dex, side, 1 - side, events);
            if self.is_over() {
                return;
            }
        }
    }

    fn check_faint(
        &mut self,
        dex: &dyn Dex,
        side: SideId,
        opponent: SideId,
        events: &mut Vec<BattleEvent>,
    ) {
        if self.is_over() {
            return;
        }
        let s = &self.sides[side as usize];
        if !s.active().is_fainted() || s.needs_replacement {
            return;
        }
        let party = s.active as u8;
        // Avoid duplicate faint events for the same creature.
        if events.iter().any(|e| matches!(e, BattleEvent::Fainted { side: fs, party: fp } if *fs == side && *fp == party)) {
            return;
        }
        events.push(BattleEvent::Fainted { side, party });
        self.award_experience(dex, opponent, side, events);
        let s = &mut self.sides[side as usize];
        if s.all_fainted() {
            self.finish(Outcome::Won { winner: opponent }, events);
        } else {
            s.needs_replacement = true;
        }
    }

    fn award_experience(
        &mut self,
        dex: &dyn Dex,
        receiver: SideId,
        fainted: SideId,
        events: &mut Vec<BattleEvent>,
    ) {
        if !self.sides[receiver as usize].gains_experience {
            return;
        }
        let foe = self.active(fainted);
        let Some(foe_def) = dex.species(&foe.creature.species) else {
            return;
        };
        let foe_level = foe.creature.level;
        let base_exp = foe_def.base_exp;
        let trainer = self.kind == BattleKind::Trainer;
        let profile = self.profile.clone();

        let side = &mut self.sides[receiver as usize];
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
        // Participation is reset once experience for this foe is shared.
        for c in &mut side.party {
            c.participated = false;
        }
        let active = side.active;
        side.party[active].participated = true;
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
        effects: Vec::new(),
    }
}
