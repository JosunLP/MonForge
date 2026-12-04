//! Creation of creature instances from species definitions.

use crate::{Rng, RuleProfile, experience::exp_for_level, stats::calc_stats};
use monforge_domain::{
    ContentId, Creature, CreatureIdentity, Dex, Gender, MoveSlot, Nature, Origin, StatBlock,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FactoryError {
    #[error("unknown species `{0}`")]
    UnknownSpecies(ContentId),
    #[error("unknown move `{0}`")]
    UnknownMove(ContentId),
    #[error("level {0} is outside 1..=100")]
    InvalidLevel(u8),
}

/// Generates a wild/gift creature with random individual values.
pub fn generate(
    profile: &RuleProfile,
    dex: &dyn Dex,
    species: &ContentId,
    level: u8,
    rng: &mut Rng,
) -> Result<Creature, FactoryError> {
    if !(1..=100).contains(&level) {
        return Err(FactoryError::InvalidLevel(level));
    }
    let def = dex
        .species(species)
        .ok_or_else(|| FactoryError::UnknownSpecies(species.clone()))?;

    let max_iv = u32::from(profile.max_iv());
    let mut ivs = StatBlock::default();
    for stat in monforge_domain::Stat::ALL {
        ivs.set(stat, rng.below(max_iv + 1) as u16);
    }
    let personality = rng.next_u32();
    let nature = if profile.gen_no() >= 3 {
        Nature::from_index((personality % 25) as u8)
    } else {
        Nature::Hardy
    };
    let gender = match def.female_eighths {
        None => Gender::Genderless,
        Some(f) if rng.below(8) < u32::from(f) => Gender::Female,
        Some(_) => Gender::Male,
    };
    let shiny = if profile.gen_no() >= 3 {
        let (n, d) = profile.shiny_chance();
        rng.ratio(n, d)
    } else {
        gen2_shiny_dvs(&ivs)
    };

    // The last four moves learnable at or below `level`.
    let mut learned: Vec<&ContentId> = Vec::new();
    for (lv, mv) in &def.learnset {
        if *lv <= level && !learned.contains(&mv) {
            learned.push(mv);
        }
    }
    let skip = learned.len().saturating_sub(4);
    let mut moves = Vec::new();
    for id in learned.into_iter().skip(skip) {
        let m = dex
            .move_def(id)
            .ok_or_else(|| FactoryError::UnknownMove(id.clone()))?;
        moves.push(MoveSlot {
            id: id.clone(),
            pp: m.pp,
            max_pp: m.pp,
        });
    }

    let ability = if profile.has_abilities() && !def.abilities.is_empty() {
        Some(def.abilities[(personality & 1) as usize % def.abilities.len()].clone())
    } else {
        None
    };

    let evs = StatBlock::default();
    let stats = calc_stats(profile, &def.base_stats, &ivs, &evs, nature, level);
    Ok(Creature {
        species: species.clone(),
        nickname: None,
        level,
        experience: exp_for_level(def.growth_rate, level),
        identity: CreatureIdentity {
            personality,
            gender,
            nature,
            shiny,
        },
        ivs,
        evs,
        current_hp: stats.hp,
        status: None,
        moves,
        ability,
        held_item: None,
        friendship: 70,
        origin: Origin {
            met_level: level,
            ..Origin::default()
        },
    })
}

/// Extra shiny rolls (generation 4+): parents from games of different
/// languages add 4 (generation 4) or 5 (generation 5+); the shiny charm adds
/// 2 from Black 2/White 2.
pub fn extra_shiny_rolls(profile: &RuleProfile, masuda: bool, charm: bool) -> u32 {
    let mut extra = 0;
    if masuda && profile.gen_no() >= 4 {
        extra += if profile.gen_no() == 4 { 4 } else { 5 };
    }
    if charm && profile.has_charms() {
        extra += 2;
    }
    extra
}

/// Rolls the shiny chance `extra` more times for a creature that is not
/// shiny yet (generation 3+; generation 2 shininess follows the DVs).
pub fn reroll_shiny(profile: &RuleProfile, c: &mut Creature, extra: u32, rng: &mut Rng) {
    if profile.gen_no() < 3 || c.identity.shiny {
        return;
    }
    let (n, d) = profile.shiny_chance();
    c.identity.shiny = (0..extra).any(|_| rng.ratio(n, d));
}

/// Gen 2 shininess is derived from DVs: Defense, Speed and Special 10;
/// Attack 2, 3, 6, 7, 10, 11, 14 or 15.
pub fn gen2_shiny_dvs(dvs: &StatBlock) -> bool {
    dvs.defense == 10 && dvs.speed == 10 && dvs.sp_attack == 10 && (dvs.attack & 2) == 2
}
