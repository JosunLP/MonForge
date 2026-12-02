//! Event scripts (concept §10).
//!
//! Scripts are data: a list of [`Step`]s with flag-based branches. The
//! [`ScriptRunner`] walks them one instruction at a time; the caller
//! applies each [`Op`] (show text, give items, start a battle …) and
//! resumes. The runner is serialisable, so a save made in the middle of
//! a script continues at the same instruction.

use crate::map::Point;
use monforge_domain::ContentId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Say {
        text: String,
    },
    GiveItem {
        item: ContentId,
        #[serde(default = "one")]
        count: u16,
    },
    TakeItem {
        item: ContentId,
        #[serde(default = "one")]
        count: u16,
    },
    GiveCreature {
        species: ContentId,
        level: u8,
    },
    GiveMoney {
        amount: u32,
    },
    SetFlag {
        flag: String,
    },
    ClearFlag {
        flag: String,
    },
    IfFlag {
        flag: String,
        #[serde(default)]
        then: Vec<Step>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Step>,
    },
    IfItem {
        item: ContentId,
        #[serde(default)]
        then: Vec<Step>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Step>,
    },
    /// Fully heals the party.
    Heal,
    /// Starts a trainer battle; the script ends if the player loses.
    Battle {
        trainer: ContentId,
    },
    Warp {
        map: ContentId,
        to: Point,
    },
    /// Opens a shop selling these items; the script continues once the
    /// player leaves the shop.
    Shop {
        items: Vec<ContentId>,
    },
    /// Opens the daycare (concept §8.9); the script continues once the
    /// player leaves it.
    Daycare,
}

const fn one() -> u16 {
    1
}

/// Operations the caller has to perform. Branches are resolved by the
/// runner and never surface as operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Say(String),
    GiveItem(ContentId, u16),
    TakeItem(ContentId, u16),
    GiveCreature(ContentId, u8),
    GiveMoney(u32),
    SetFlag(String),
    ClearFlag(String),
    Heal,
    Battle(ContentId),
    Warp(ContentId, Point),
    Shop(Vec<ContentId>),
    Daycare,
}

/// Answers the runner's questions about game state.
pub trait ScriptContext {
    fn flag(&self, flag: &str) -> bool;
    fn has_item(&self, item: &ContentId) -> bool;
}

/// Position inside a script, including nested branches.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScriptRunner {
    /// Owner of the script (map id and NPC id) for resuming after load.
    pub source: Option<(ContentId, String)>,
    frames: Vec<(Vec<Step>, usize)>,
}

impl ScriptRunner {
    pub fn new(source: Option<(ContentId, String)>, steps: Vec<Step>) -> Self {
        Self {
            source,
            frames: vec![(steps, 0)],
        }
    }

    pub fn is_finished(&self) -> bool {
        self.frames.is_empty()
    }

    /// Stops the script (e.g. after a lost battle).
    pub fn abort(&mut self) {
        self.frames.clear();
    }

    /// Returns the next operation, evaluating branches against `ctx` at
    /// the moment they are reached.
    pub fn next(&mut self, ctx: &dyn ScriptContext) -> Option<Op> {
        loop {
            let (steps, idx) = self.frames.last_mut()?;
            let Some(step) = steps.get(*idx).cloned() else {
                self.frames.pop();
                continue;
            };
            *idx += 1;
            let branch = |cond: bool, then: Vec<Step>, otherwise: Vec<Step>| {
                if cond { then } else { otherwise }
            };
            return Some(match step {
                Step::Say { text } => Op::Say(text),
                Step::GiveItem { item, count } => Op::GiveItem(item, count),
                Step::TakeItem { item, count } => Op::TakeItem(item, count),
                Step::GiveCreature { species, level } => Op::GiveCreature(species, level),
                Step::GiveMoney { amount } => Op::GiveMoney(amount),
                Step::SetFlag { flag } => Op::SetFlag(flag),
                Step::ClearFlag { flag } => Op::ClearFlag(flag),
                Step::Heal => Op::Heal,
                Step::Battle { trainer } => Op::Battle(trainer),
                Step::Warp { map, to } => Op::Warp(map, to),
                Step::Shop { items } => Op::Shop(items),
                Step::Daycare => Op::Daycare,
                Step::IfFlag {
                    flag,
                    then,
                    otherwise,
                } => {
                    let body = branch(ctx.flag(&flag), then, otherwise);
                    self.frames.push((body, 0));
                    continue;
                }
                Step::IfItem {
                    item,
                    then,
                    otherwise,
                } => {
                    let body = branch(ctx.has_item(&item), then, otherwise);
                    self.frames.push((body, 0));
                    continue;
                }
            });
        }
    }
}

/// Visits every step of a script, including nested branches.
pub fn walk(steps: &[Step], f: &mut dyn FnMut(&Step)) {
    for s in steps {
        f(s);
        if let Step::IfFlag {
            then, otherwise, ..
        }
        | Step::IfItem {
            then, otherwise, ..
        } = s
        {
            walk(then, f);
            walk(otherwise, f);
        }
    }
}
