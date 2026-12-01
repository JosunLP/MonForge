//! Trainer and wild AI (concept §8.5).
//!
//! The AI only reads information that is public to its side: its own
//! creatures and the visible species/types of the opposing creatures.

use crate::{Action, Battle, Position, SideId};
use monforge_domain::{Dex, MoveCategory, MoveTarget};
use monforge_rules::{Rng, typechart::effectiveness};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPolicy {
    /// Uniformly random legal move (wild creatures).
    Random,
    /// Picks the move with the highest expected damage.
    #[default]
    Greedy,
}

/// A scored candidate, exposed for the diagnostic view (concept §14.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub action: Action,
    pub score: u32,
}

/// Scores every legal move action (with its best target) for a position.
pub fn score_moves(battle: &Battle, dex: &dyn Dex, pos: Position) -> Vec<Candidate> {
    let me = battle.combatant(pos);
    let foes: Vec<Position> = battle.live_slots(1 - pos.side);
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
            let stab = if me.types.contains(&mv.ty) { 3 } else { 2 };
            let acc = u32::from(mv.accuracy.unwrap_or(100));
            let score_vs = |foe: Position| {
                let eff = effectiveness(&battle.profile, mv.ty, &battle.combatant(foe).types);
                u32::from(mv.power) * stab * u32::from(eff.0) * acc / 800
            };
            let (score, target) = match mv.target {
                MoveTarget::AllOpponents => (foes.iter().map(|f| score_vs(*f)).sum::<u32>(), None),
                MoveTarget::AllOthers => {
                    // Hitting the own ally counts against the move.
                    let gain: u32 = foes.iter().map(|f| score_vs(*f)).sum();
                    let loss: u32 = battle
                        .live_slots(pos.side)
                        .into_iter()
                        .filter(|a| *a != pos)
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
            let action = Action::Move { slot, target };
            Some(Candidate { action, score })
        })
        .collect()
}

/// Chooses an action for one position for one turn.
pub fn choose_action(
    battle: &Battle,
    dex: &dyn Dex,
    pos: Position,
    policy: AiPolicy,
    rng: &mut Rng,
) -> Option<Action> {
    let candidates = score_moves(battle, dex, pos);
    if candidates.is_empty() {
        return battle.legal_actions(pos).first().cloned();
    }
    match policy {
        AiPolicy::Random => {
            let i = rng.below(candidates.len() as u32) as usize;
            Some(candidates[i].action.clone())
        }
        AiPolicy::Greedy => {
            let best = candidates.iter().map(|c| c.score).max()?;
            let top: Vec<_> = candidates.iter().filter(|c| c.score == best).collect();
            let i = rng.below(top.len() as u32) as usize;
            Some(top[i].action.clone())
        }
    }
}

/// Chooses actions for every live position of a side.
pub fn choose_actions(
    battle: &Battle,
    dex: &dyn Dex,
    side: SideId,
    policy: AiPolicy,
    rng: &mut Rng,
) -> Vec<(Position, Action)> {
    battle
        .live_slots(side)
        .into_iter()
        .filter_map(|pos| choose_action(battle, dex, pos, policy, rng).map(|a| (pos, a)))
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
