//! Damage formulas per generation (concept §8.3).
//!
//! Gen 1–2, gen 3–4 and gen 5–6 use different formulas and rounding.
//! Gen 5+ applies modifiers in 4096ths with "round half down", as in the
//! reference games.

use crate::{Effectiveness, RuleProfile};
use serde::{Deserialize, Serialize};

/// Weather influence on the move being used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WeatherModifier {
    #[default]
    None,
    Boosted,
    Weakened,
}

/// All inputs to a single damage calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageInput {
    pub level: u8,
    pub power: u16,
    /// Attacking stat after stages (and crit stage handling).
    pub attack: u32,
    /// Defending stat after stages.
    pub defense: u32,
    pub stab: bool,
    /// STAB is 2× instead of 1.5× (generation 4+ ability).
    pub adaptability: bool,
    pub effectiveness: Effectiveness,
    pub critical: bool,
    /// Attacker is burned and the move is physical.
    pub burned_physical: bool,
    /// Move hits more than one target.
    pub spread: bool,
    pub weather: WeatherModifier,
    /// Random roll within [`RuleProfile::damage_roll`].
    pub roll: u32,
    /// Remaining multiplier from items and abilities in 4096ths
    /// (4096 = 1×), applied last.
    pub final_modifier: u32,
}

/// Multiplies by `m/4096` and rounds half down.
pub fn poke_round(value: u32, m: u32) -> u32 {
    ((u64::from(value) * u64::from(m) + 2047) / 4096) as u32
}

/// Calculates damage. Immune matchups return 0; otherwise at least 1.
pub fn calc_damage(profile: &RuleProfile, i: &DamageInput) -> u32 {
    if i.effectiveness.is_immune() || i.power == 0 {
        return 0;
    }
    let damage = match profile.gen_no() {
        1 | 2 => gen12(profile, i),
        3 | 4 => gen34(profile, i),
        _ => gen56(profile, i),
    };
    damage.max(1)
}

fn base(level: u32, i: &DamageInput) -> u32 {
    let defense = i.defense.max(1);
    (2 * level / 5 + 2) * u32::from(i.power) * i.attack / defense / 50
}

fn gen12(profile: &RuleProfile, i: &DamageInput) -> u32 {
    let mut atk = i.attack;
    let mut def = i.defense.max(1);
    if atk > 255 || def > 255 {
        atk = (atk / 4).max(1);
        def = (def / 4).max(1);
    }
    let level = u32::from(i.level)
        * if i.critical && profile.gen_no() == 1 {
            2
        } else {
            1
        };
    let mut d = (2 * level / 5 + 2) * u32::from(i.power) * atk / def / 50;
    if i.burned_physical {
        d /= 2;
    }
    d = d.min(997) + 2;
    if i.critical && profile.gen_no() == 2 {
        d *= 2;
    }
    if matches!(i.weather, WeatherModifier::Boosted) {
        d = d * 3 / 2;
    } else if matches!(i.weather, WeatherModifier::Weakened) {
        d /= 2;
    }
    if i.stab {
        d += d / 2;
    }
    d = i.effectiveness.apply(d);
    if d > 1 {
        d = d * i.roll / 255;
    }
    d * i.final_modifier / 4096
}

fn gen34(profile: &RuleProfile, i: &DamageInput) -> u32 {
    let mut d = base(u32::from(i.level), i);
    if i.burned_physical {
        d /= 2;
    }
    if i.spread {
        d = if profile.gen_no() == 3 {
            d / 2
        } else {
            d * 3 / 4
        };
    }
    match i.weather {
        WeatherModifier::Boosted => d = d * 3 / 2,
        WeatherModifier::Weakened => d /= 2,
        WeatherModifier::None => {}
    }
    d += 2;
    if i.critical {
        let (n, den) = profile.crit_multiplier();
        d = d * n / den;
    }
    d = d * i.roll / 100;
    if i.stab {
        d = if i.adaptability { d * 2 } else { d * 3 / 2 };
    }
    i.effectiveness.apply(d) * i.final_modifier / 4096
}

fn gen56(profile: &RuleProfile, i: &DamageInput) -> u32 {
    let mut d = base(u32::from(i.level), i) + 2;
    if i.spread {
        d = poke_round(d, 3072);
    }
    match i.weather {
        WeatherModifier::Boosted => d = poke_round(d, 6144),
        WeatherModifier::Weakened => d = poke_round(d, 2048),
        WeatherModifier::None => {}
    }
    if i.critical {
        let (n, den) = profile.crit_multiplier();
        d = poke_round(d, 4096 * n / den);
    }
    d = d * i.roll / 100;
    if i.stab {
        d = poke_round(d, if i.adaptability { 8192 } else { 6144 });
    }
    d = i.effectiveness.apply(d);
    if i.burned_physical {
        d = poke_round(d, 2048);
    }
    poke_round(d, i.final_modifier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};

    fn input() -> DamageInput {
        DamageInput {
            level: 50,
            power: 80,
            attack: 120,
            defense: 100,
            stab: true,
            adaptability: false,
            effectiveness: Effectiveness(8),
            critical: false,
            burned_physical: false,
            spread: false,
            weather: WeatherModifier::None,
            roll: 100,
            final_modifier: 4096,
        }
    }

    #[test]
    fn gen6_max_roll() {
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        // base: floor(floor(22*80*120/100)/50)+2 = floor(2112/50)+2 = 44
        // STAB: pokeRound(44*1.5)=66, ×2 = 132
        assert_eq!(calc_damage(&xy, &input()), 132);
        let min = DamageInput {
            roll: 85,
            ..input()
        };
        // 44*85/100=37, STAB pokeRound(55.5)=55 (half down), ×2=110
        assert_eq!(calc_damage(&xy, &min), 110);
    }

    #[test]
    fn crit_multiplier_differs() {
        let bw = RuleProfile::new(Edition::BlackWhite, Compatibility::EditionAccurate);
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        let crit = DamageInput {
            critical: true,
            stab: false,
            effectiveness: Effectiveness::NEUTRAL,
            ..input()
        };
        assert_eq!(calc_damage(&bw, &crit), 88);
        assert_eq!(calc_damage(&xy, &crit), 66);
    }

    #[test]
    fn immunity_and_minimum() {
        let dp = RuleProfile::new(Edition::DiamondPearl, Compatibility::EditionAccurate);
        let immune = DamageInput {
            effectiveness: Effectiveness::IMMUNE,
            ..input()
        };
        assert_eq!(calc_damage(&dp, &immune), 0);
        let weak = DamageInput {
            power: 1,
            attack: 1,
            defense: 500,
            stab: false,
            effectiveness: Effectiveness(1),
            roll: 85,
            ..input()
        };
        assert_eq!(calc_damage(&dp, &weak), 1);
    }

    #[test]
    fn adaptability_and_final_modifier() {
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        let adapt = DamageInput {
            adaptability: true,
            ..input()
        };
        // 44 × 2 (adaptability) × 2 (super effective) = 176
        assert_eq!(calc_damage(&xy, &adapt), 176);
        let orb = DamageInput {
            final_modifier: 5324,
            ..input()
        };
        // pokeRound(132 × 5324/4096) = pokeRound(171.57) = 172
        assert_eq!(calc_damage(&xy, &orb), 172);
    }

    #[test]
    fn poke_round_half_down() {
        assert_eq!(poke_round(37, 6144), 55); // 55.5 → 55
        assert_eq!(poke_round(38, 6144), 57);
        assert_eq!(poke_round(3, 6144), 4); // 4.5 → 4
    }
}
