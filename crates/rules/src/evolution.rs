//! Evolution checks (concept §8.8). Currently: level-based evolution.
//! Further triggers (items, trade, friendship, time, …) are tracked in the
//! feature register as `EVO-*`.

use crate::{RuleProfile, stats::calc_stats};
use monforge_domain::{ContentId, Creature, Dex, StatBlock};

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

/// Returns the target species if the creature currently qualifies for a
/// level-based evolution.
pub fn pending_level_evolution(dex: &dyn Dex, c: &Creature) -> Option<ContentId> {
    let def = dex.species(&c.species)?;
    match &def.evolves_at_level {
        Some((lv, target)) if c.level >= *lv => Some(target.clone()),
        _ => None,
    }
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
