//! Trainer and wild AI (concept §8.5).
//!
//! The AI only reads information that is public to its side: its own
//! creatures and the visible species/types of the opposing active creature.

use crate::{Action, Battle, SideId};
use monforge_domain::{Dex, MoveCategory};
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

/// Scores every legal move action for the given side.
pub fn score_moves(battle: &Battle, dex: &dyn Dex, side: SideId) -> Vec<Candidate> {
    let me = battle.active(side);
    let foe = battle.active(1 - side);
    battle
        .legal_actions(side)
        .into_iter()
        .filter_map(|action| {
            let Action::Move { slot } = action else {
                return (action == Action::Struggle).then_some(Candidate { action, score: 1 });
            };
            let slot_def = me.creature.moves.get(usize::from(slot))?;
            let mv = dex.move_def(&slot_def.id)?;
            let score = if mv.category == MoveCategory::Status {
                // Status moves are worth more early in the battle.
                if battle.turn <= 1 { 30 } else { 5 }
            } else {
                let eff = effectiveness(&battle.profile, mv.ty, &foe.types);
                let stab = if me.types.contains(&mv.ty) { 3 } else { 2 };
                let acc = u32::from(mv.accuracy.unwrap_or(100));
                u32::from(mv.power) * stab * u32::from(eff.0) * acc / 800
            };
            Some(Candidate { action, score })
        })
        .collect()
}

/// Chooses an action for one turn.
pub fn choose_action(
    battle: &Battle,
    dex: &dyn Dex,
    side: SideId,
    policy: AiPolicy,
    rng: &mut Rng,
) -> Option<Action> {
    let candidates = score_moves(battle, dex, side);
    if candidates.is_empty() {
        return battle.legal_actions(side).first().copied();
    }
    match policy {
        AiPolicy::Random => {
            let i = rng.below(candidates.len() as u32) as usize;
            Some(candidates[i].action)
        }
        AiPolicy::Greedy => {
            let best = candidates.iter().map(|c| c.score).max()?;
            let top: Vec<_> = candidates.iter().filter(|c| c.score == best).collect();
            let i = rng.below(top.len() as u32) as usize;
            Some(top[i].action)
        }
    }
}

/// Picks a replacement after a faint: the healthiest remaining creature.
pub fn choose_replacement(battle: &Battle, side: SideId) -> Option<u8> {
    let s = battle.side(side);
    s.party
        .iter()
        .enumerate()
        .filter(|(i, c)| *i != s.active && !c.is_fainted())
        .max_by_key(|(i, c)| (c.hp(), usize::MAX - i))
        .map(|(i, _)| i as u8)
}
