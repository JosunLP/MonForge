//! # MonForge Breeding
//!
//! Daycare, breeding compatibility, egg generation with per-generation
//! inheritance, egg cycles and hatching (concept §8.9). Deterministic:
//! randomness comes from the caller's [`Rng`], steps are explicit inputs.
//!
//! Generation differences that are modelled:
//!
//! | Rule | Gen 2 | Gen 3 | Gen 4 | Gen 5 | Gen 6 |
//! |---|---|---|---|---|---|
//! | Hatch level | 5 | 5 | 1 | 1 | 1 |
//! | Steps per egg cycle | 256 | 256 | 255 | 257 | 257 |
//! | Individual values | Defense and Special DV | 3 draws, see below | 3 IVs, power items | 3 IVs, power items | 3 IVs (5 with `breed_iv_count`), power items |
//! | Nature item | — | Emerald: mother/universal partner, 50 % | mother/universal partner, 50 % | BW: either parent 50 %, B2W2: 100 % | either parent, 100 % |
//! | Ability | random | random | random | mother's slot 80 % | species parent's slot 80 % |
//! | Egg moves | father | father | father | father | both parents |
//! | Machine moves | father | father | father | father | — |
//!
//! Gen 3 draws three IVs with the original's index bug: the second draw
//! cannot be HP, the third neither HP nor Defense, and repeats happen.

use monforge_domain::{
    AbilityEffect, Charm, ContentId, Creature, Dex, EggGroup, Gender, HeldEffect, MoveSlot, Nature,
    SpeciesDef, Stat,
};
use monforge_rules::evolution::creature_stats;
use monforge_rules::experience::exp_for_level;
use monforge_rules::factory::{extra_shiny_rolls, gen2_shiny_dvs, generate, reroll_shiny};
use monforge_rules::{Edition, Rng, RuleProfile};
use serde::{Deserialize, Serialize};

/// Boarders a daycare holds.
pub const DAYCARE_SLOTS: usize = 2;
/// Steps between two egg checks.
pub const EGG_CHECK_STEPS: u16 = 256;
/// Friendship of a freshly hatched creature (generations 2–6).
pub const HATCH_FRIENDSHIP: u8 = 120;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BreedError {
    #[error("this rule profile has no breeding")]
    NotAvailable,
    #[error("the daycare is full")]
    DaycareFull,
    #[error("no boarder in slot {0}")]
    NoSuchSlot(usize),
    #[error("unknown species `{0}`")]
    UnknownSpecies(ContentId),
    #[error("these creatures cannot breed")]
    Incompatible,
}

/// A creature left at the daycare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boarder {
    pub creature: Creature,
    /// Level when deposited (for the fee).
    pub deposited_level: u8,
}

/// An egg: the creature it will hatch into and the steps left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Egg {
    pub creature: Creature,
    pub steps_left: u32,
}

/// Daycare state (save data).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Daycare {
    pub boarders: Vec<Boarder>,
    /// An egg waiting to be collected.
    pub egg: Option<Egg>,
    /// Steps since the last egg check.
    pub counter: u16,
}

/// Something that happened during a daycare step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaycareEvent {
    /// A boarder gained a level (index, new level).
    LevelUp { boarder: usize, level: u8 },
    /// An egg was found.
    EggFound,
}

/// Steps per egg cycle.
pub fn steps_per_cycle(profile: &RuleProfile) -> u32 {
    match profile.gen_no() {
        ..=3 => 256,
        4 => 255,
        _ => 257,
    }
}

/// The level a creature hatches at.
pub fn hatch_level(profile: &RuleProfile) -> u8 {
    if profile.gen_no() <= 3 { 5 } else { 1 }
}

fn is_universal(def: &SpeciesDef) -> bool {
    def.egg_groups.contains(&EggGroup::Ditto)
}

fn can_breed_at_all(def: &SpeciesDef) -> bool {
    !def.egg_groups.is_empty() && !def.egg_groups.contains(&EggGroup::Undiscovered)
}

/// Egg chance per check in percent, 0 when the pair cannot breed.
/// Same species: 70 % (different trainers) or 50 %; different species:
/// 50 % or 20 % (generation 2–6 values without charms).
pub fn compatibility(dex: &dyn Dex, a: &Creature, b: &Creature) -> u8 {
    let (Some(da), Some(db)) = (dex.species(&a.species), dex.species(&b.species)) else {
        return 0;
    };
    if !can_breed_at_all(da) || !can_breed_at_all(db) {
        return 0;
    }
    let (ua, ub) = (is_universal(da), is_universal(db));
    let ok = match (ua, ub) {
        (true, true) => false,
        (true, false) | (false, true) => true,
        (false, false) => {
            let opposite = matches!(
                (a.identity.gender, b.identity.gender),
                (Gender::Male, Gender::Female) | (Gender::Female, Gender::Male)
            );
            opposite && da.egg_groups.iter().any(|g| db.egg_groups.contains(g))
        }
    };
    if !ok {
        return 0;
    }
    let same_species = a.species == b.species && !ua && !ub;
    let same_trainer = a.origin.trainer_id == b.origin.trainer_id
        && a.origin.original_trainer == b.origin.original_trainer;
    match (same_species, same_trainer) {
        (true, false) => 70,
        (true, true) | (false, false) => 50,
        (false, true) => 20,
    }
}

/// Egg chance with an egg charm in the bag (Black 2/White 2+):
/// 20 → 40, 50 → 80, 70 → 88 percent. Without the charm, or before the
/// charm exists, the chance is unchanged.
pub fn egg_chance(profile: &RuleProfile, base: u8, charm: bool) -> u8 {
    if !charm || !profile.has_charms() {
        return base;
    }
    match base {
        0 => 0,
        1..=20 => 40,
        21..=50 => 80,
        _ => 88,
    }
}

/// The charms of the items in the bag, sorted and without duplicates.
pub fn bag_charms<'a>(dex: &dyn Dex, items: impl IntoIterator<Item = &'a ContentId>) -> Vec<Charm> {
    let mut charms: Vec<Charm> = items
        .into_iter()
        .filter_map(|i| dex.item(i))
        .flat_map(|d| d.charms.iter().copied())
        .collect();
    charms.sort();
    charms.dedup();
    charms
}

/// Leaves a creature at the daycare.
pub fn deposit(
    profile: &RuleProfile,
    daycare: &mut Daycare,
    c: Creature,
) -> Result<(), BreedError> {
    if !profile.has_breeding() {
        return Err(BreedError::NotAvailable);
    }
    if daycare.boarders.len() >= DAYCARE_SLOTS {
        return Err(BreedError::DaycareFull);
    }
    daycare.boarders.push(Boarder {
        deposited_level: c.level,
        creature: c,
    });
    Ok(())
}

/// The fee to take a boarder back: 100 plus 100 per level gained.
pub fn fee(boarder: &Boarder) -> u32 {
    100 + 100
        * u32::from(
            boarder
                .creature
                .level
                .saturating_sub(boarder.deposited_level),
        )
}

/// Takes a boarder back. The caller charges [`fee`].
pub fn withdraw(daycare: &mut Daycare, slot: usize) -> Result<Creature, BreedError> {
    if slot >= daycare.boarders.len() {
        return Err(BreedError::NoSuchSlot(slot));
    }
    Ok(daycare.boarders.remove(slot).creature)
}

/// One step of the player: boarders gain one experience point, every
/// [`EGG_CHECK_STEPS`] steps a compatible pair may produce an egg.
pub fn step(
    profile: &RuleProfile,
    dex: &dyn Dex,
    daycare: &mut Daycare,
    charms: &[Charm],
    rng: &mut Rng,
) -> Vec<DaycareEvent> {
    let mut events = Vec::new();
    for (i, b) in daycare.boarders.iter_mut().enumerate() {
        if gain_exp(profile, dex, &mut b.creature, 1) {
            events.push(DaycareEvent::LevelUp {
                boarder: i,
                level: b.creature.level,
            });
        }
    }
    daycare.counter += 1;
    if daycare.counter >= EGG_CHECK_STEPS {
        daycare.counter = 0;
        if daycare.egg.is_none()
            && let [a, b] = daycare.boarders.as_slice()
        {
            let chance = egg_chance(
                profile,
                compatibility(dex, &a.creature, &b.creature),
                charms.contains(&Charm::Eggs),
            );
            if chance > 0
                && rng.percent(u32::from(chance))
                && let Ok(egg) = make_egg_with(profile, dex, &a.creature, &b.creature, charms, rng)
            {
                daycare.egg = Some(egg);
                events.push(DaycareEvent::EggFound);
            }
        }
    }
    events
}

/// Adds experience; on level-up the creature learns new level-up moves,
/// forgetting its oldest move when it knows four. Returns whether it
/// gained a level.
fn gain_exp(profile: &RuleProfile, dex: &dyn Dex, c: &mut Creature, amount: u32) -> bool {
    let Some(def) = dex.species(&c.species) else {
        return false;
    };
    c.experience = c.experience.saturating_add(amount);
    let mut leveled = false;
    while c.level < 100 && c.experience >= exp_for_level(def.growth_rate, c.level + 1) {
        let old_max = creature_stats(profile, dex, c).map_or(0, |s| s.hp);
        c.level += 1;
        leveled = true;
        let new_max = creature_stats(profile, dex, c).map_or(old_max, |s| s.hp);
        if c.current_hp > 0 {
            c.current_hp += new_max.saturating_sub(old_max);
        }
        for (lv, mv) in &def.learnset {
            if *lv == c.level {
                learn(dex, &mut c.moves, mv);
            }
        }
    }
    leveled
}

/// Appends a move unless known; drops the oldest move beyond four.
fn learn(dex: &dyn Dex, moves: &mut Vec<MoveSlot>, id: &ContentId) {
    if moves.iter().any(|m| &m.id == id) {
        return;
    }
    let Some(def) = dex.move_def(id) else { return };
    moves.push(MoveSlot {
        id: id.clone(),
        pp: def.pp,
        max_pp: def.pp,
    });
    if moves.len() > 4 {
        moves.remove(0);
    }
}

/// The first stage of an evolution line.
pub fn base_form(dex: &dyn Dex, species: &ContentId) -> ContentId {
    let mut current = species.clone();
    // Bounded walk: evolution chains are short, cycles are rejected by
    // content validation, this guards against them anyway.
    for _ in 0..16 {
        match dex.pre_evolution(&current) {
            Some(prev) => current = prev,
            None => break,
        }
    }
    current
}

/// The species an egg hatches as: the base form of the species parent. A
/// baby with a `breed_item` (generation 3+) needs a parent holding that
/// item; otherwise the egg hatches as the next stage of the chain.
pub fn offspring_species(
    profile: &RuleProfile,
    dex: &dyn Dex,
    species_parent: &ContentId,
    a: &Creature,
    b: &Creature,
) -> ContentId {
    let mut chain = vec![species_parent.clone()];
    for _ in 0..16 {
        match chain.last().and_then(|s| dex.pre_evolution(s)) {
            Some(prev) => chain.push(prev),
            None => break,
        }
    }
    let base = chain[chain.len() - 1].clone();
    if profile.gen_no() >= 3
        && chain.len() >= 2
        && let Some(item) = dex.species(&base).and_then(|d| d.breed_item.as_ref())
        && ![a, b].iter().any(|c| c.held_item.as_ref() == Some(item))
    {
        return chain[chain.len() - 2].clone();
    }
    base
}

fn held_effects<'a>(dex: &'a dyn Dex, c: &Creature) -> &'a [HeldEffect] {
    c.held_item
        .as_ref()
        .and_then(|i| dex.item(i))
        .map_or(&[], |d| d.held.as_slice())
}

fn holds_nature_item(dex: &dyn Dex, c: &Creature) -> bool {
    held_effects(dex, c)
        .iter()
        .any(|h| matches!(h, HeldEffect::BreedNature))
}

/// Creates the egg of a compatible pair (concept §8.9).
pub fn make_egg(
    profile: &RuleProfile,
    dex: &dyn Dex,
    a: &Creature,
    b: &Creature,
    rng: &mut Rng,
) -> Result<Egg, BreedError> {
    make_egg_with(profile, dex, a, b, &[], rng)
}

/// Like [`make_egg`], with the charms in the player's bag.
pub fn make_egg_with(
    profile: &RuleProfile,
    dex: &dyn Dex,
    a: &Creature,
    b: &Creature,
    charms: &[Charm],
    rng: &mut Rng,
) -> Result<Egg, BreedError> {
    if !profile.has_breeding() {
        return Err(BreedError::NotAvailable);
    }
    if compatibility(dex, a, b) == 0 {
        return Err(BreedError::Incompatible);
    }
    let def = |c: &Creature| {
        dex.species(&c.species)
            .ok_or_else(|| BreedError::UnknownSpecies(c.species.clone()))
    };
    let (da, db) = (def(a)?, def(b)?);
    // The species parent: the non-universal one, else the female.
    let (species_parent, other) = if is_universal(da) {
        (b, a)
    } else if is_universal(db) || a.identity.gender == Gender::Female {
        (a, b)
    } else {
        (b, a)
    };
    let universal_present = is_universal(da) || is_universal(db);
    let mother = [a, b]
        .into_iter()
        .find(|c| c.identity.gender == Gender::Female);
    let father = [a, b]
        .into_iter()
        .find(|c| c.identity.gender == Gender::Male)
        .filter(|_| !universal_present);

    let species = offspring_species(profile, dex, &species_parent.species, a, b);
    let offspring_def = dex
        .species(&species)
        .ok_or_else(|| BreedError::UnknownSpecies(species.clone()))?;
    let level = hatch_level(profile);
    let mut child = generate(profile, dex, &species, level, rng)
        .map_err(|_| BreedError::UnknownSpecies(species.clone()))?;

    inherit_values(profile, dex, &mut child, a, b, mother, rng);
    inherit_nature(
        profile,
        dex,
        &mut child,
        a,
        b,
        mother,
        universal_present,
        rng,
    );
    inherit_ability(
        profile,
        dex,
        &mut child,
        offspring_def,
        species_parent,
        other,
        rng,
    );
    inherit_moves(profile, dex, &mut child, offspring_def, a, b, father);

    // Generation 6: the mother passes on her ball (also with a universal
    // partner); otherwise the egg hatches in the default ball.
    child.origin.ball = if profile.gen_no() >= 6 {
        mother.and_then(|m| m.origin.ball.clone())
    } else {
        None
    };
    let masuda = matches!(
        (&a.origin.language, &b.origin.language),
        (Some(x), Some(y)) if x != y
    );
    let extra = extra_shiny_rolls(profile, masuda, charms.contains(&Charm::Shiny));
    reroll_shiny(profile, &mut child, extra, rng);
    child.friendship = HATCH_FRIENDSHIP;
    child.origin.met_level = level;
    child.experience = exp_for_level(offspring_def.growth_rate, level);
    if let Some(stats) = creature_stats(profile, dex, &child) {
        child.current_hp = stats.hp;
    }
    Ok(Egg {
        steps_left: u32::from(offspring_def.egg_cycles) * steps_per_cycle(profile),
        creature: child,
    })
}

fn inherit_values(
    profile: &RuleProfile,
    dex: &dyn Dex,
    child: &mut Creature,
    a: &Creature,
    b: &Creature,
    mother: Option<&Creature>,
    rng: &mut Rng,
) {
    if profile.gen_no() == 2 {
        // DVs come from the universal partner, else from the parent of the
        // opposite gender (the mother for male or genderless offspring).
        let universal = [a, b]
            .into_iter()
            .find(|c| dex.species(&c.species).is_some_and(is_universal));
        let source = universal.or_else(|| match child.identity.gender {
            Gender::Female => [a, b]
                .into_iter()
                .find(|c| c.identity.gender == Gender::Male),
            _ => mother,
        });
        if let Some(p) = source {
            child.ivs.defense = p.ivs.defense;
            let special = if rng.percent(50) {
                p.ivs.sp_attack
            } else {
                p.ivs.sp_attack ^ 8
            };
            child.ivs.sp_attack = special;
            child.ivs.sp_defense = special;
        }
        child.identity.shiny = gen2_shiny_dvs(&child.ivs);
        return;
    }
    if profile.gen_no() < 3 {
        return;
    }
    let count = [a, b]
        .into_iter()
        .flat_map(|p| held_effects(dex, p).iter())
        .filter_map(|h| match h {
            HeldEffect::BreedIvCount { count } if profile.gen_no() >= 6 => Some(*count),
            _ => None,
        })
        .max()
        .unwrap_or(3)
        .min(6);
    let mut remaining: Vec<Stat> = Stat::ALL.to_vec();
    let mut picks: Vec<(Stat, &Creature)> = Vec::new();
    if profile.gen_no() >= 4 {
        let power: Vec<(Stat, &Creature)> = [a, b]
            .into_iter()
            .flat_map(|p| {
                held_effects(dex, p).iter().filter_map(move |h| match h {
                    HeldEffect::BreedStat { stat } => Some((*stat, p)),
                    _ => None,
                })
            })
            .collect();
        if !power.is_empty() {
            let (stat, p) = power[rng.below(power.len() as u32) as usize];
            remaining.retain(|s| *s != stat);
            picks.push((stat, p));
        }
    }
    if profile.gen_no() == 3 {
        // Gen 3 quirk: a stat is drawn from the list, but the entry at the
        // loop index is removed instead of the drawn one. So the second
        // draw never yields HP, the third neither HP nor Defense, and the
        // same stat may be drawn twice (fewer than three inherited IVs).
        for i in 0..3 {
            let stat = remaining[rng.below(remaining.len() as u32) as usize];
            let parent = if rng.percent(50) { a } else { b };
            picks.push((stat, parent));
            remaining.remove(i);
        }
    }
    while picks.len() < usize::from(count) && !remaining.is_empty() {
        let stat = remaining.remove(rng.below(remaining.len() as u32) as usize);
        let parent = if rng.percent(50) { a } else { b };
        picks.push((stat, parent));
    }
    for (stat, parent) in picks {
        child.ivs.set(stat, parent.ivs.get(stat));
    }
}

#[allow(clippy::too_many_arguments)]
fn inherit_nature(
    profile: &RuleProfile,
    dex: &dyn Dex,
    child: &mut Creature,
    a: &Creature,
    b: &Creature,
    mother: Option<&Creature>,
    universal_present: bool,
    rng: &mut Rng,
) {
    use Edition::*;
    let (either_parent, chance) = match profile.edition {
        Emerald | DiamondPearl | Platinum | HeartGoldSoulSilver => (false, 50),
        BlackWhite => (true, 50),
        Black2White2 | XY | OmegaRubyAlphaSapphire => (true, 100),
        _ => return,
    };
    let candidates: Vec<&Creature> = [a, b]
        .into_iter()
        .filter(|p| holds_nature_item(dex, p))
        .filter(|p| {
            either_parent
                || mother.is_some_and(|m| std::ptr::eq(m, *p))
                || (universal_present && dex.species(&p.species).is_some_and(is_universal))
        })
        .collect();
    if candidates.is_empty() || !rng.percent(chance) {
        return;
    }
    let source = candidates[rng.below(candidates.len() as u32) as usize];
    set_nature(profile, dex, child, source.identity.nature);
}

/// Sets the nature by adjusting the personality value (generation 3+
/// derives nature from it) and keeps personality-derived abilities in sync.
fn set_nature(profile: &RuleProfile, dex: &dyn Dex, child: &mut Creature, nature: Nature) {
    let idx = Nature::ALL.iter().position(|n| *n == nature).unwrap_or(0) as u32;
    let p = child.identity.personality;
    let base = p - p % 25;
    child.identity.personality = base.checked_add(idx).unwrap_or(base - 25 + idx);
    child.identity.nature = nature;
    if profile.gen_no() <= 4
        && let Some(def) = dex.species(&child.species)
        && !def.abilities.is_empty()
    {
        let slot = (child.identity.personality & 1) as usize % def.abilities.len();
        child.ability = Some(def.abilities[slot].clone());
    }
}

fn inherit_ability(
    profile: &RuleProfile,
    dex: &dyn Dex,
    child: &mut Creature,
    offspring: &SpeciesDef,
    species_parent: &Creature,
    other: &Creature,
    rng: &mut Rng,
) {
    if profile.gen_no() < 5 || offspring.abilities.is_empty() {
        return;
    }
    // Generation 5: only a mother passes her slot; generation 6: the
    // species parent does (a father bred with a universal partner too).
    let passes = match profile.gen_no() {
        5 => {
            species_parent.identity.gender == Gender::Female
                && other.identity.gender != Gender::Female
        }
        _ => true,
    };
    let slot = species_parent.ability.as_ref().and_then(|ab| {
        dex.species(&species_parent.species)
            .and_then(|d| d.abilities.iter().position(|x| x == ab))
    });
    let slot = match slot {
        Some(s) if passes && rng.percent(80) => s,
        _ => rng.below(offspring.abilities.len() as u32) as usize,
    };
    child.ability = Some(offspring.abilities[slot.min(offspring.abilities.len() - 1)].clone());
}

fn inherit_moves(
    profile: &RuleProfile,
    dex: &dyn Dex,
    child: &mut Creature,
    offspring: &SpeciesDef,
    a: &Creature,
    b: &Creature,
    father: Option<&Creature>,
) {
    let knows = |c: &Creature, id: &ContentId| c.moves.iter().any(|m| &m.id == id);
    // Level-up moves both parents know.
    for (_, mv) in &offspring.learnset {
        if knows(a, mv) && knows(b, mv) {
            learn(dex, &mut child.moves, mv);
        }
    }
    // Machine moves the father knows and the offspring can learn from a
    // move-teaching item (generations 2–5).
    if profile.gen_no() <= 5
        && let Some(father) = father
    {
        for mv in &offspring.machine_moves {
            if knows(father, mv) {
                learn(dex, &mut child.moves, mv);
            }
        }
    }
    // Egg moves: from the father, in generation 6 from either parent.
    let sources: Vec<&Creature> = if profile.gen_no() >= 6 {
        vec![a, b]
    } else {
        father.into_iter().collect()
    };
    for mv in &offspring.egg_moves {
        if sources.iter().any(|p| knows(p, mv)) {
            learn(dex, &mut child.moves, mv);
        }
    }
}

/// Whether a party ability speeds up hatching (generation 3+).
pub fn faster_hatching(profile: &RuleProfile, dex: &dyn Dex, party: &[Creature]) -> bool {
    profile.gen_no() >= 3
        && party.iter().filter(|c| !c.is_fainted()).any(|c| {
            c.ability
                .as_ref()
                .and_then(|a| dex.ability(a))
                .is_some_and(|a| {
                    a.effects
                        .iter()
                        .any(|e| matches!(e, AbilityEffect::FasterHatching))
                })
        })
}

/// Advances carried eggs by one step; returns the indices of eggs that
/// became ready to hatch with this step (in ascending order).
pub fn step_eggs(eggs: &mut [Egg], faster: bool) -> Vec<usize> {
    let amount = if faster { 2 } else { 1 };
    let mut ready = Vec::new();
    for (i, egg) in eggs.iter_mut().enumerate() {
        if egg.steps_left == 0 {
            continue;
        }
        egg.steps_left = egg.steps_left.saturating_sub(amount);
        if egg.steps_left == 0 {
            ready.push(i);
        }
    }
    ready
}

/// Hatches an egg; `trainer` and `trainer_id` become the original trainer.
pub fn hatch(egg: Egg, trainer: &str, trainer_id: u32) -> Creature {
    let mut c = egg.creature;
    c.origin.original_trainer = trainer.to_string();
    c.origin.trainer_id = trainer_id;
    c
}

#[cfg(test)]
mod tests;
