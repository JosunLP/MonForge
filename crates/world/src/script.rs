//! Event scripts (concept §10).
//!
//! Scripts are data: a list of [`Step`]s with flag-based branches. The
//! [`ScriptRunner`] walks them one instruction at a time; the caller
//! applies each [`Op`] (show text, give items, start a battle …) and
//! resumes. The runner is serialisable, so a save made in the middle of
//! a script continues at the same instruction.

use crate::map::{Direction, Point};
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
    /// Makes a defeated trainer battle again: clears its defeat flag, so it
    /// spots the player and fights again (rematch).
    ResetTrainer {
        trainer: ContentId,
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
    /// Branches on the game clock (Gen 2+): true if the time of day is
    /// one of `times` and the weekday one of `weekdays` (an empty list
    /// matches all).
    IfTime {
        #[serde(default)]
        times: Vec<monforge_domain::TimeOfDay>,
        #[serde(default)]
        weekdays: Vec<crate::Weekday>,
        /// Seasons (Black/White and Black 2/White 2 only).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seasons: Vec<crate::Season>,
        #[serde(default)]
        then: Vec<Step>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Step>,
    },
    /// Fully heals the party.
    Heal,
    /// Changes the friendship of the first party member by `amount`
    /// (Gen 2+, massage-like; held-item and ball boosts apply to gains).
    Friendship {
        amount: i16,
    },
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
    /// Opens a move tutor teaching these moves for `price` money each to
    /// species that list them in `tutor_moves` (concept §8.3); the script
    /// continues once the player leaves.
    MoveTutor {
        moves: Vec<ContentId>,
        #[serde(default)]
        price: u32,
    },
    /// Opens the move reminder: relearning forgotten level-up moves, each
    /// for one `cost` item if given (concept §8.3).
    MoveReminder {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<ContentId>,
    },
    /// Sets a script variable.
    SetVar {
        var: String,
        value: i64,
    },
    /// Adds to a script variable (negative amounts subtract).
    AddVar {
        var: String,
        amount: i64,
    },
    /// Branches on a variable; unset variables are 0.
    IfVar {
        var: String,
        #[serde(default)]
        cmp: Compare,
        value: i64,
        #[serde(default)]
        then: Vec<Step>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Step>,
    },
    /// Asks the player to pick one option; its steps run next.
    Choice {
        text: String,
        options: Vec<ChoiceOption>,
    },
    /// Walks an NPC of the current map along a path.
    MoveNpc {
        npc: String,
        path: Vec<Direction>,
    },
    /// Walks the player along a path (no encounters, no warps).
    MovePlayer {
        path: Vec<Direction>,
    },
    /// Turns an NPC, or the player when `npc` is omitted.
    Face {
        #[serde(default)]
        npc: Option<String>,
        direction: Direction,
    },
    /// Sets a variable to a random value in `min..=max`, drawn from the
    /// game's deterministic random generator.
    RandomVar {
        var: String,
        min: i64,
        max: i64,
    },
    /// Pauses the script for `millis` milliseconds of real time; the
    /// player cannot act meanwhile. A save made while waiting resumes
    /// after the pause.
    Wait {
        millis: u32,
    },
}

/// Comparison of an `if_var` step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    #[default]
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Compare {
    pub fn holds(self, left: i64, right: i64) -> bool {
        match self {
            Self::Eq => left == right,
            Self::Ne => left != right,
            Self::Lt => left < right,
            Self::Le => left <= right,
            Self::Gt => left > right,
            Self::Ge => left >= right,
        }
    }
}

/// One answer of a `choice` step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    /// Text key or literal label.
    pub label: String,
    #[serde(default)]
    pub steps: Vec<Step>,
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
    Friendship(i16),
    Battle(ContentId),
    Warp(ContentId, Point),
    Shop(Vec<ContentId>),
    Daycare,
    /// A move tutor: offered moves and the price per move.
    MoveTutor(Vec<ContentId>, u32),
    /// The move reminder and the item it takes per move.
    MoveReminder(Option<ContentId>),
    SetVar(String, i64),
    AddVar(String, i64),
    /// Waits for [`ScriptRunner::choose`]; repeated until answered.
    Choice {
        text: String,
        labels: Vec<String>,
    },
    MoveNpc(String, Vec<Direction>),
    MovePlayer(Vec<Direction>),
    Face(Option<String>, Direction),
    /// Set the variable to a random value in `min..=max`.
    RandomVar(String, i64, i64),
    /// Pause for the given milliseconds.
    Wait(u32),
}

/// Answers the runner's questions about game state.
pub trait ScriptContext {
    fn flag(&self, flag: &str) -> bool;
    fn has_item(&self, item: &ContentId) -> bool;
    /// A script variable; unset variables are 0.
    fn var(&self, _name: &str) -> i64 {
        0
    }
    /// The game clock (time of day, weekday).
    fn clock(&self) -> crate::GameClock {
        crate::GameClock::default()
    }
}

/// Position inside a script, including nested branches.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScriptRunner {
    /// Owner of the script (map id and NPC id) for resuming after load.
    pub source: Option<(ContentId, String)>,
    frames: Vec<(Vec<Step>, usize)>,
    /// An unanswered `choice` step.
    #[serde(default)]
    pending: Option<(String, Vec<ChoiceOption>)>,
}

impl ScriptRunner {
    pub fn new(source: Option<(ContentId, String)>, steps: Vec<Step>) -> Self {
        Self {
            source,
            frames: vec![(steps, 0)],
            pending: None,
        }
    }

    /// Answers the pending choice; its steps run next. Returns false if
    /// no choice is pending or the index is out of range.
    pub fn choose(&mut self, index: usize) -> bool {
        let Some((_, options)) = &self.pending else {
            return false;
        };
        let Some(option) = options.get(index) else {
            return false;
        };
        let steps = option.steps.clone();
        self.pending = None;
        self.frames.push((steps, 0));
        true
    }

    pub fn is_finished(&self) -> bool {
        self.frames.is_empty()
    }

    /// Stops the script (e.g. after a lost battle).
    pub fn abort(&mut self) {
        self.frames.clear();
        self.pending = None;
    }

    /// Returns the next operation, evaluating branches against `ctx` at
    /// the moment they are reached.
    pub fn next(&mut self, ctx: &dyn ScriptContext) -> Option<Op> {
        if let Some((text, options)) = &self.pending {
            return Some(Op::Choice {
                text: text.clone(),
                labels: options.iter().map(|o| o.label.clone()).collect(),
            });
        }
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
                Step::ResetTrainer { trainer } => {
                    Op::ClearFlag(crate::TrainerDef::defeat_flag(&trainer))
                }
                Step::Heal => Op::Heal,
                Step::Friendship { amount } => Op::Friendship(amount),
                Step::Battle { trainer } => Op::Battle(trainer),
                Step::Warp { map, to } => Op::Warp(map, to),
                Step::Shop { items } => Op::Shop(items),
                Step::SetVar { var, value } => Op::SetVar(var, value),
                Step::AddVar { var, amount } => Op::AddVar(var, amount),
                Step::MoveNpc { npc, path } => Op::MoveNpc(npc, path),
                Step::MovePlayer { path } => Op::MovePlayer(path),
                Step::Face { npc, direction } => Op::Face(npc, direction),
                Step::RandomVar { var, min, max } => Op::RandomVar(var, min, max),
                Step::Wait { millis } => Op::Wait(millis),
                Step::Choice { text, options } => {
                    let labels = options.iter().map(|o| o.label.clone()).collect();
                    self.pending = Some((text.clone(), options));
                    Op::Choice { text, labels }
                }
                Step::IfVar {
                    var,
                    cmp,
                    value,
                    then,
                    otherwise,
                } => {
                    let body = branch(cmp.holds(ctx.var(&var), value), then, otherwise);
                    self.frames.push((body, 0));
                    continue;
                }
                Step::Daycare => Op::Daycare,
                Step::MoveTutor { moves, price } => Op::MoveTutor(moves, price),
                Step::MoveReminder { cost } => Op::MoveReminder(cost),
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
                Step::IfTime {
                    times,
                    weekdays,
                    seasons,
                    then,
                    otherwise,
                } => {
                    let clock = ctx.clock();
                    let cond = (times.is_empty() || times.contains(&clock.time_of_day()))
                        && (weekdays.is_empty() || weekdays.contains(&clock.weekday()))
                        && (seasons.is_empty() || seasons.contains(&clock.season()));
                    let body = branch(cond, then, otherwise);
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
        match s {
            Step::IfFlag {
                then, otherwise, ..
            }
            | Step::IfItem {
                then, otherwise, ..
            }
            | Step::IfVar {
                then, otherwise, ..
            }
            | Step::IfTime {
                then, otherwise, ..
            } => {
                walk(then, f);
                walk(otherwise, f);
            }
            Step::Choice { options, .. } => {
                for o in options {
                    walk(&o.steps, f);
                }
            }
            _ => {}
        }
    }
}
