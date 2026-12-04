//! Trainer and wild AI (concept §8.5).
//!
//! The AI only reads information that is public to its side: its own
//! creatures and the visible species/types of the opposing creatures.

use crate::{Action, Battle, Position, SideId};
use monforge_domain::{
    ContentId, Dex, MoveCategory, MoveDef, MoveEffect, MoveTarget, Type, UseEffect,
};
use monforge_rules::{Rng, typechart::effectiveness};
use serde::{Deserialize, Serialize};

pub use monforge_domain::AiPolicy;

/// A scored candidate, exposed for the diagnostic view (concept §14.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub action: Action,
    pub score: u32,
}

/// Expected-damage score of a damaging move used by a creature of
/// `user_types` against the creature at `foe`.
fn damage_score(battle: &Battle, user_types: &[Type], mv: &MoveDef, foe: Position) -> u32 {
    if mv.category == MoveCategory::Status {
        return 0;
    }
    let stab = if user_types.contains(&mv.ty) { 3 } else { 2 };
    let acc = u32::from(mv.accuracy.unwrap_or(100));
    let eff = effectiveness(&battle.profile, mv.ty, &battle.combatant(foe).types);
    u32::from(mv.power) * stab * u32::from(eff.0) * acc / 800
}

/// Scores every legal move action (with its best target) for a position.
pub fn score_moves(battle: &Battle, dex: &dyn Dex, pos: Position) -> Vec<Candidate> {
    let me = battle.combatant(pos);
    let foes: Vec<Position> = battle.adjacent_opponents(pos);
    battle
        .legal_actions(pos)
        .into_iter()
        .filter_map(|action| {
            let Action::Move { slot, .. } = action else {
                return (action == Action::Struggle).then_some(Candidate { action, score: 1 });
            };
            let slot_def = me.creature.moves.get(usize::from(slot))?;
            let mv = dex.move_def(&slot_def.id)?;
            if mv.category == MoveCategory::Status {
                // Status moves are worth more early in the battle.
                let score = if battle.turn <= 1 { 30 } else { 5 };
                return Some(Candidate { action, score });
            }
            let score_vs = |foe: Position| damage_score(battle, &me.types, mv, foe);
            let (score, target) = match mv.target {
                MoveTarget::AllOpponents => (foes.iter().map(|f| score_vs(*f)).sum::<u32>(), None),
                MoveTarget::AllOthers => {
                    // Hitting the own ally counts against the move.
                    let gain: u32 = foes.iter().map(|f| score_vs(*f)).sum();
                    let loss: u32 = battle
                        .live_slots(pos.side)
                        .into_iter()
                        .filter(|a| *a != pos && battle.adjacent(pos, *a))
                        .map(score_vs)
                        .sum();
                    (gain.saturating_sub(loss), None)
                }
                _ => foes
                    .iter()
                    .map(|f| (score_vs(*f), Some(*f)))
                    .max_by_key(|(s, f)| (*s, std::cmp::Reverse(f.map(|p| p.slot))))
                    .unwrap_or((0, None)),
            };
            let action = Action::Move {
                slot,
                target,
                switch_to: None,
            };
            Some(Candidate { action, score })
        })
        .collect()
}

/// What the positions of one side already decided this turn, so that
/// partners do not pick the same reserve or the last copy of an item.
#[derive(Debug, Clone, Default)]
struct Plan {
    reserves: Vec<u8>,
    items: Vec<ContentId>,
    targets: Vec<Position>,
}

/// Chooses an action for one position for one turn.
pub fn choose_action(
    battle: &Battle,
    dex: &dyn Dex,
    pos: Position,
    policy: AiPolicy,
    rng: &mut Rng,
) -> Option<Action> {
    choose_planned(battle, dex, pos, policy, rng, &mut Plan::default())
}

fn choose_planned(
    battle: &Battle,
    dex: &dyn Dex,
    pos: Position,
    policy: AiPolicy,
    rng: &mut Rng,
    plan: &mut Plan,
) -> Option<Action> {
    if policy == AiPolicy::Smart {
        if let Some(a) = heal_action(battle, dex, pos, plan) {
            return Some(a);
        }
        if let Some(a) = cure_action(battle, dex, pos, plan) {
            return Some(a);
        }
        if let Some(a) = switch_action(battle, dex, pos, plan) {
            return Some(a);
        }
    }
    let candidates = score_moves(battle, dex, pos);
    if candidates.is_empty() {
        return battle.legal_actions(pos).first().cloned();
    }
    let action = match policy {
        AiPolicy::Random => {
            let i = rng.below(candidates.len() as u32) as usize;
            candidates[i].action.clone()
        }
        AiPolicy::Greedy | AiPolicy::Smart => {
            let best = candidates.iter().map(|c| c.score).max()?;
            let top: Vec<_> = candidates.iter().filter(|c| c.score == best).collect();
            let i = rng.below(top.len() as u32) as usize;
            top[i].action.clone()
        }
    };
    let action = if policy == AiPolicy::Smart {
        let action = spread_target(battle, dex, pos, action, plan);
        pivot_target(battle, dex, pos, action, plan)
    } else {
        action
    };
    if let Action::Move {
        target: Some(t), ..
    } = action
    {
        plan.targets.push(t);
    }
    Some(action)
}

/// Uses the strongest healing item of the bag below a quarter of the HP.
fn heal_action(battle: &Battle, dex: &dyn Dex, pos: Position, plan: &mut Plan) -> Option<Action> {
    let c = battle.combatant(pos);
    if c.hp() == 0 || u32::from(c.hp()) * 4 > u32::from(c.max_hp()) {
        return None;
    }
    let side = battle.side(pos.side);
    let party = side.active[usize::from(pos.slot)] as u8;
    let heal = |id: &ContentId| match dex.item(id).and_then(|d| d.use_effect.as_ref()) {
        Some(UseEffect::HealHp { amount }) => Some(amount.map_or(u32::MAX, u32::from)),
        _ => None,
    };
    let item = side
        .bag
        .iter()
        .filter(|(id, n)| {
            let planned = plan.items.iter().filter(|i| *i == id).count();
            usize::from(*n) > planned
        })
        .filter_map(|(id, _)| heal(id).map(|h| (h, id)))
        .max_by_key(|(h, id)| (*h, std::cmp::Reverse((*id).clone())))
        .map(|(_, id)| id.clone())?;
    let action = Action::UseItem {
        item: item.clone(),
        party: Some(party),
    };
    battle.validate(dex, pos, &action).ok()?;
    plan.items.push(item);
    Some(action)
}

/// Cures the active creature's status with a bag item, preferring an
/// item for exactly that status over one that cures everything.
fn cure_action(battle: &Battle, dex: &dyn Dex, pos: Position, plan: &mut Plan) -> Option<Action> {
    let c = battle.combatant(pos);
    let status = c.creature.status?;
    if c.hp() == 0 {
        return None;
    }
    let side = battle.side(pos.side);
    let party = side.active[usize::from(pos.slot)] as u8;
    let item = side
        .bag
        .iter()
        .filter(|(id, n)| usize::from(*n) > plan.items.iter().filter(|i| *i == id).count())
        .filter_map(
            |(id, _)| match dex.item(id).and_then(|d| d.use_effect.as_ref()) {
                Some(UseEffect::CureStatus { status: Some(s) }) if *s == status => Some((0, id)),
                Some(UseEffect::CureStatus { status: None }) => Some((1, id)),
                _ => None,
            },
        )
        .min_by_key(|(rank, id)| (*rank, (*id).clone()))
        .map(|(_, id)| id.clone())?;
    let action = Action::UseItem {
        item: item.clone(),
        party: Some(party),
    };
    battle.validate(dex, pos, &action).ok()?;
    plan.items.push(item);
    Some(action)
}

/// Best damage score of a party member's moves against the live foes.
fn best_score(battle: &Battle, dex: &dyn Dex, side: SideId, party: usize) -> u32 {
    let c = &battle.side(side).party[party];
    let foes = battle.live_slots(1 - side);
    c.creature
        .moves
        .iter()
        .enumerate()
        .filter(|(i, m)| m.pp > 0 && c.choice_lock.is_none_or(|l| usize::from(l) == *i))
        .filter_map(|(_, m)| dex.move_def(&m.id))
        .flat_map(|mv| foes.iter().map(|f| damage_score(battle, &c.types, mv, *f)))
        .max()
        .unwrap_or(0)
}

/// Switches to a reserve that hits the foes at least twice as hard.
fn switch_action(battle: &Battle, dex: &dyn Dex, pos: Position, plan: &mut Plan) -> Option<Action> {
    let side = battle.side(pos.side);
    let current = best_score(battle, dex, pos.side, side.active[usize::from(pos.slot)]);
    let (score, party) = side
        .reserves()
        .into_iter()
        .filter(|i| !plan.reserves.contains(&(*i as u8)))
        .map(|i| (best_score(battle, dex, pos.side, i), i as u8))
        .max_by_key(|(s, i)| (*s, std::cmp::Reverse(*i)))?;
    if score == 0 || score < current.saturating_mul(2).max(1) {
        return None;
    }
    let action = Action::Switch { party };
    battle.validate(dex, pos, &action).ok()?;
    plan.reserves.push(party);
    Some(action)
}

/// For a pivot move, picks the reserve with the best damage score that
/// no partner plans to send in.
fn pivot_target(
    battle: &Battle,
    dex: &dyn Dex,
    pos: Position,
    action: Action,
    plan: &mut Plan,
) -> Action {
    let Action::Move { slot, target, .. } = action else {
        return action;
    };
    let pivot = battle
        .combatant(pos)
        .creature
        .moves
        .get(usize::from(slot))
        .and_then(|m| dex.move_def(&m.id))
        .is_some_and(|mv| mv.effects.contains(&MoveEffect::Pivot));
    if !pivot || !battle.profile.has_pivot_moves() {
        return action;
    }
    let pick = battle
        .side(pos.side)
        .reserves()
        .into_iter()
        .filter(|i| !plan.reserves.contains(&(*i as u8)))
        .map(|i| (best_score(battle, dex, pos.side, i), i as u8))
        .max_by_key(|(s, i)| (*s, std::cmp::Reverse(*i)))
        .map(|(_, i)| i);
    if let Some(i) = pick {
        plan.reserves.push(i);
    }
    Action::Move {
        slot,
        target,
        switch_to: pick,
    }
}

/// Retargets a single-target move to a foe the partner does not attack
/// yet when it is almost as effective there (at least three quarters).
fn spread_target(
    battle: &Battle,
    dex: &dyn Dex,
    pos: Position,
    action: Action,
    plan: &Plan,
) -> Action {
    let Action::Move {
        slot,
        target: Some(t),
        switch_to,
    } = action
    else {
        return action;
    };
    if !plan.targets.contains(&t) {
        return action;
    }
    let me = battle.combatant(pos);
    let Some(mv) = me
        .creature
        .moves
        .get(usize::from(slot))
        .and_then(|m| dex.move_def(&m.id))
    else {
        return action;
    };
    let best = damage_score(battle, &me.types, mv, t);
    battle
        .adjacent_opponents(pos)
        .into_iter()
        .filter(|f| *f != t && !plan.targets.contains(f))
        .map(|f| (damage_score(battle, &me.types, mv, f), f))
        .filter(|(s, _)| s * 4 >= best * 3)
        .max_by_key(|(s, f)| (*s, std::cmp::Reverse(f.slot)))
        .map_or(action, |(_, f)| Action::Move {
            slot,
            target: Some(f),
            switch_to,
        })
}

/// Chooses actions for every live position of a side.
pub fn choose_actions(
    battle: &Battle,
    dex: &dyn Dex,
    side: SideId,
    policy: AiPolicy,
    rng: &mut Rng,
) -> Vec<(Position, Action)> {
    let mut plan = Plan::default();
    battle
        .live_slots(side)
        .into_iter()
        .filter_map(|pos| {
            choose_planned(battle, dex, pos, policy, rng, &mut plan).map(|a| (pos, a))
        })
        .collect()
}

/// Picks a replacement after a faint: the healthiest remaining creature.
pub fn choose_replacement(battle: &Battle, side: SideId) -> Option<u8> {
    let s = battle.side(side);
    s.reserves()
        .into_iter()
        .max_by_key(|i| (s.party[*i].hp(), usize::MAX - i))
        .map(|i| i as u8)
}

/// Fills every pending slot of a side with the AI's replacement choice.
pub fn auto_replace(battle: &mut Battle, side: SideId) -> Vec<crate::BattleEvent> {
    let mut events = Vec::new();
    for pos in battle.pending_replacements(side) {
        if let Some(r) = choose_replacement(battle, side)
            && let Ok(e) = battle.replace(pos, r)
        {
            events.extend(e);
        }
    }
    events
}
