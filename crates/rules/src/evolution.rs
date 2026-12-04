//! Evolution checks (concept §8.8): level-up, item and trade triggers with
//! conditions (friendship, time of day, moves, location, gender, held item,
//! party, stats, personality), each gated by the generation that
//! introduced it.

use crate::{
    Rng, RuleProfile,
    factory::{FactoryError, generate},
    stats::calc_stats,
};
use monforge_domain::{
    CatchEffect, ContentId, Creature, DayPhase, Dex, EvolutionCondition, EvolutionMethod,
    EvolutionSpawn, EvolutionTrigger, HeldEffect, StatBlock, StatRelation, TimeOfDay, Type,
    UseEffect,
};

/// Recomputes the stats of a creature from its species definition.
pub fn creature_stats(profile: &RuleProfile, dex: &dyn Dex, c: &Creature) -> Option<StatBlock> {
    let def = dex.species(&c.species)?;
    Some(calc_stats(
        profile,
        &def.base_stats,
        &c.ivs,
        &c.evs,
        c.identity.nature,
        c.level,
    ))
}

/// Everything outside the creature an evolution check may look at. Time
/// is an explicit input (concept §5.2).
#[derive(Debug, Clone, Default)]
pub struct EvolutionContext<'a> {
    pub time: Option<TimeOfDay>,
    /// Current map id.
    pub location: Option<&'a str>,
    /// The other party members (species and types), excluding the creature.
    pub party: Vec<(ContentId, Vec<Type>)>,
    /// The species received in a trade (trade trigger only).
    pub traded_for: Option<ContentId>,
    /// It rains on the current map (overworld weather).
    pub raining: bool,
    /// The device is held upside down (reported by the platform layer).
    pub upside_down: bool,
}

/// The generation that introduced a trigger.
pub fn trigger_generation(trigger: &EvolutionTrigger) -> u8 {
    match trigger {
        EvolutionTrigger::LevelUp | EvolutionTrigger::UseItem { .. } | EvolutionTrigger::Trade => 1,
    }
}

/// The generation that introduced a condition.
pub fn condition_generation(condition: &EvolutionCondition) -> u8 {
    use EvolutionCondition::*;
    match condition {
        MinLevel { .. } => 1,
        MinFriendship { .. } | TimeOfDay { .. } | HoldsItem { .. } | Stats { .. } => 2,
        PersonalityLow | PersonalityHigh => 3,
        KnowsMove { .. } | AtLocation { .. } | Gender { .. } | PartyHas { .. } => 4,
        KnowsMoveOfType { .. } | PartyHasType { .. } | TradedFor { .. } => 5,
        Raining | UpsideDown => 6,
    }
    .max(match condition {
        // Fairy-type moves only exist from generation 6.
        KnowsMoveOfType { r#type } if *r#type == Type::Fairy => 6,
        _ => 0,
    })
}

/// The first generation in which a method can occur.
pub fn method_generation(method: &EvolutionMethod) -> u8 {
    method
        .conditions
        .iter()
        .map(condition_generation)
        .chain([trigger_generation(&method.trigger)])
        .chain(method.spawn.as_ref().map(|_| 3))
        .max()
        .unwrap_or(1)
}

fn trigger_matches(expected: &EvolutionTrigger, actual: &EvolutionTrigger) -> bool {
    match (expected, actual) {
        (EvolutionTrigger::UseItem { item: a }, EvolutionTrigger::UseItem { item: b }) => a == b,
        (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

fn condition_holds(
    profile: &RuleProfile,
    dex: &dyn Dex,
    c: &Creature,
    ctx: &EvolutionContext<'_>,
    condition: &EvolutionCondition,
) -> bool {
    use EvolutionCondition::*;
    match condition {
        MinLevel { level } => c.level >= *level,
        MinFriendship { value } => c.friendship >= *value,
        TimeOfDay { phase } => ctx.time.is_some_and(|t| match phase {
            DayPhase::Day => t.is_daytime(),
            DayPhase::Night => !t.is_daytime(),
        }),
        KnowsMove { r#move } => c.moves.iter().any(|m| m.id == *r#move),
        KnowsMoveOfType { r#type } => c
            .moves
            .iter()
            .any(|m| dex.move_def(&m.id).is_some_and(|d| d.ty == *r#type)),
        AtLocation { map } => ctx
            .location
            .is_some_and(|here| match map.strip_suffix('*') {
                Some(prefix) => here.starts_with(prefix),
                None => here == map,
            }),
        Gender { gender } => c.identity.gender == *gender,
        HoldsItem { item } => c.held_item.as_ref() == Some(item),
        PartyHas { species } => ctx.party.iter().any(|(s, _)| s == species),
        PartyHasType { r#type } => ctx.party.iter().any(|(_, t)| t.contains(r#type)),
        Stats { relation } => creature_stats(profile, dex, c).is_some_and(|s| {
            let actual = match s.attack.cmp(&s.defense) {
                std::cmp::Ordering::Greater => StatRelation::AttackHigher,
                std::cmp::Ordering::Less => StatRelation::DefenseHigher,
                std::cmp::Ordering::Equal => StatRelation::Equal,
            };
            actual == *relation
        }),
        PersonalityLow => (c.identity.personality >> 16) % 10 < 5,
        PersonalityHigh => (c.identity.personality >> 16) % 10 >= 5,
        TradedFor { species } => ctx.traded_for.as_ref() == Some(species),
        Raining => ctx.raining,
        UpsideDown => ctx.upside_down,
    }
}

/// The first method of the creature's species that applies to `trigger`
/// in this profile and context.
pub fn find_evolution(
    profile: &RuleProfile,
    dex: &dyn Dex,
    c: &Creature,
    trigger: &EvolutionTrigger,
    ctx: &EvolutionContext<'_>,
) -> Option<EvolutionMethod> {
    let def = dex.species(&c.species)?;
    def.evolution_methods().into_iter().find(|m| {
        trigger_matches(&m.trigger, trigger)
            && method_generation(m) <= profile.gen_no()
            && dex.species(&m.into).is_some()
            && m.conditions
                .iter()
                .all(|cond| condition_holds(profile, dex, c, ctx, cond))
    })
}

/// Evolves the creature into `target`, keeping damage taken constant.
pub fn evolve(profile: &RuleProfile, dex: &dyn Dex, c: &mut Creature, target: &ContentId) -> bool {
    let Some(old) = creature_stats(profile, dex, c) else {
        return false;
    };
    let Some(def) = dex.species(target) else {
        return false;
    };
    let new = calc_stats(
        profile,
        &def.base_stats,
        &c.ivs,
        &c.evs,
        c.identity.nature,
        c.level,
    );
    let damage = old.hp.saturating_sub(c.current_hp);
    c.species = target.clone();
    c.current_hp = if c.current_hp == 0 {
        0
    } else {
        new.hp.saturating_sub(damage).max(1)
    };
    true
}

/// Applies a method: evolves and consumes a held item it required.
pub fn apply_evolution(
    profile: &RuleProfile,
    dex: &dyn Dex,
    c: &mut Creature,
    method: &EvolutionMethod,
) -> bool {
    if !evolve(profile, dex, c, &method.into) {
        return false;
    }
    if method
        .conditions
        .iter()
        .any(|cond| matches!(cond, EvolutionCondition::HoldsItem { .. }))
    {
        c.held_item = None;
    }
    true
}

/// Friendship lost when fainting in battle (generation 2+): 1 point.
pub fn friendship_on_faint(profile: &RuleProfile, friendship: u8) -> u8 {
    if profile.gen_no() < 2 {
        return friendship;
    }
    friendship.saturating_sub(1)
}

/// Steps after which every party member gains one friendship point
/// (generation 2+): 512 in generation 2, 128 from generation 3.
pub fn friendship_step_interval(profile: &RuleProfile) -> Option<u32> {
    match profile.gen_no() {
        ..=1 => None,
        2 => Some(512),
        _ => Some(128),
    }
}

/// Applies a friendship change of an item (generation 2+), clamped to
/// 0..=255.
pub fn friendship_change(profile: &RuleProfile, friendship: u8, amount: i16) -> u8 {
    if profile.gen_no() < 2 {
        return friendship;
    }
    (i16::from(friendship) + amount).clamp(0, 255) as u8
}

/// Changes the friendship of `creature` by `amount` (generation 2+).
/// From generation 3, gains (`amount > 0`) are scaled by a held
/// friendship-boost item (`percent`, rounded down) and raised by the
/// friendship bonus of the creature's ball; losses are unchanged.
pub fn gain_friendship(profile: &RuleProfile, dex: &dyn Dex, creature: &mut Creature, amount: i16) {
    let mut amount = amount;
    if amount > 0 && profile.gen_no() >= 3 {
        let percent = creature
            .held_item
            .as_ref()
            .and_then(|i| dex.item(i))
            .and_then(|def| {
                def.held.iter().find_map(|h| match h {
                    HeldEffect::FriendshipBoost { percent } => Some(*percent),
                    _ => None,
                })
            })
            .unwrap_or(100);
        let bonus = creature
            .origin
            .ball
            .as_ref()
            .and_then(|b| dex.item(b))
            .and_then(|def| match &def.use_effect {
                Some(UseEffect::Ball { after_catch, .. }) => {
                    after_catch.iter().find_map(|e| match e {
                        CatchEffect::FriendshipBonus { amount } => Some(*amount),
                        _ => None,
                    })
                }
                _ => None,
            })
            .unwrap_or(0);
        let scaled = i32::from(amount) * i32::from(percent) / 100 + i32::from(bonus);
        amount = scaled.clamp(0, 255) as i16;
    }
    creature.friendship = friendship_change(profile, creature.friendship, amount);
}

/// Friendship gained on level-up (generation 2+): +5 below 100, +3 below
/// 200, +2 from 200 (generation 3+ values; generation 2 uses the same).
pub fn friendship_on_level_up(profile: &RuleProfile, friendship: u8) -> u8 {
    if profile.gen_no() < 2 {
        return friendship;
    }
    let gain = match friendship {
        0..=99 => 5,
        100..=199 => 3,
        _ => 2,
    };
    friendship.saturating_add(gain)
}

/// Creates the extra creature of an evolution (generation 3+, concept §8.8).
///
/// It has the evolved creature's level, individual values, effort values,
/// nature and origin; moves come from its own learnset. `ball` is the item
/// consumed for it, if any. Checking for a free party slot and taking the
/// item from the bag is the caller's job.
pub fn spawn_creature(
    profile: &RuleProfile,
    dex: &dyn Dex,
    parent: &Creature,
    spawn: &EvolutionSpawn,
    rng: &mut Rng,
) -> Result<Creature, FactoryError> {
    let mut c = generate(profile, dex, &spawn.species, parent.level, rng)?;
    c.ivs = parent.ivs;
    c.evs = parent.evs;
    c.identity.nature = parent.identity.nature;
    c.origin = parent.origin.clone();
    c.origin.ball = spawn.consumes_item.clone().or(c.origin.ball);
    if let Some(stats) = creature_stats(profile, dex, &c) {
        c.current_hp = stats.hp;
    }
    Ok(c)
}
