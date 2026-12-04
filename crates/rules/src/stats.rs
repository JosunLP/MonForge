//! Stat calculation and in-battle stage multipliers.

use crate::{RuleProfile, isqrt, profile::StatSystem};
use monforge_domain::{Nature, Stat, StatBlock};

/// Gen 1–2 HP DV derived from the low bits of the other DVs.
pub fn gen12_hp_dv(dvs: &StatBlock) -> u16 {
    ((dvs.attack & 1) << 3)
        | ((dvs.defense & 1) << 2)
        | ((dvs.speed & 1) << 1)
        | (dvs.sp_attack & 1)
}

/// Computes a single stat.
///
/// In gen 1 the unified *Special* stat uses `sp_attack` for base value, DV
/// and stat experience for both special stats (documented deviation from
/// the content model, which always stores two special stats).
pub fn calc_stat(
    profile: &RuleProfile,
    stat: Stat,
    base: &StatBlock,
    ivs: &StatBlock,
    evs: &StatBlock,
    nature: Nature,
    level: u8,
) -> u16 {
    let level = u32::from(level);
    let source = if profile.gen_no() == 1 && stat == Stat::SpDefense {
        Stat::SpAttack
    } else {
        stat
    };
    let b = u32::from(base.get(source));
    match profile.stat_system() {
        StatSystem::DvStatExp => {
            let dv = if stat == Stat::Hp {
                u32::from(gen12_hp_dv(ivs))
            } else {
                u32::from(ivs.get(source).min(15))
            };
            // floor(min(255, ceil(sqrt(stat_exp))) / 4)
            let raw = u64::from(evs.get(source));
            let root = isqrt(raw);
            let ceil_sqrt = if root * root == raw { root } else { root + 1 };
            let exp_term = (ceil_sqrt.min(255) / 4) as u32;
            let core = ((b + dv) * 2 + exp_term) * level / 100;
            if stat == Stat::Hp {
                (core + level + 10) as u16
            } else {
                (core + 5) as u16
            }
        }
        StatSystem::IvEvNature => {
            let iv = u32::from(ivs.get(stat).min(31));
            let ev = u32::from(evs.get(stat).min(255));
            let core = (2 * b + iv + ev / 4) * level / 100;
            if stat == Stat::Hp {
                if b == 1 {
                    // Species with a base HP of 1 always have exactly 1 HP.
                    1
                } else {
                    (core + level + 10) as u16
                }
            } else {
                ((core + 5) * nature.percent(stat) / 100) as u16
            }
        }
    }
}

/// Computes all six stats.
pub fn calc_stats(
    profile: &RuleProfile,
    base: &StatBlock,
    ivs: &StatBlock,
    evs: &StatBlock,
    nature: Nature,
    level: u8,
) -> StatBlock {
    let mut out = StatBlock::default();
    for stat in Stat::ALL {
        out.set(
            stat,
            calc_stat(profile, stat, base, ivs, evs, nature, level),
        );
    }
    out
}

/// Applies a stat stage (−6..=6) to Attack/Defense/SpAtk/SpDef/Speed.
pub fn apply_stage(value: u32, stage: i8) -> u32 {
    let s = u32::from(stage.unsigned_abs().min(6));
    if stage >= 0 {
        value * (2 + s) / 2
    } else {
        value * 2 / (2 + s)
    }
}

/// Accuracy/evasion multiplier for a stage as `(num, den)`.
///
/// Gen 1 reuses the stat stage table (25/100 … 400/100), Gen 2 has its own
/// accuracy table (33/100 … 300/100), Gen 3+ uses `(3 + s) / 3`.
pub fn accuracy_stage(profile: &RuleProfile, stage: i8) -> (u32, u32) {
    let stage = stage.clamp(-6, 6);
    let i = (stage + 6) as usize;
    match profile.gen_no() {
        1 => {
            const TABLE: [u32; 13] = [25, 28, 33, 40, 50, 66, 100, 150, 200, 250, 300, 350, 400];
            (TABLE[i], 100)
        }
        2 => {
            const TABLE: [u32; 13] = [33, 36, 43, 50, 60, 75, 100, 133, 166, 200, 233, 266, 300];
            (TABLE[i], 100)
        }
        _ => {
            let s = u32::from(stage.unsigned_abs());
            if stage >= 0 { (3 + s, 3) } else { (3, 3 + s) }
        }
    }
}

/// Hit threshold out of 256 in Gen 1–2: the move's accuracy on the
/// 0–255 scale, multiplied first by the user's accuracy stage and then by
/// the inverted evasion stage of the target, truncating after each step
/// and kept within 1..=255 (concept §8.3).
pub fn hit_threshold_classic(
    profile: &RuleProfile,
    accuracy_percent: u8,
    accuracy: i8,
    evasion: i8,
) -> u32 {
    let mut t = u32::from(accuracy_percent) * 255 / 100;
    for stage in [accuracy, evasion.saturating_neg()] {
        let (n, d) = accuracy_stage(profile, stage);
        t = t * n / d;
    }
    t.clamp(1, 255)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};

    fn p(e: Edition) -> RuleProfile {
        RuleProfile::new(e, Compatibility::EditionAccurate)
    }

    #[test]
    fn classic_hit_threshold_applies_accuracy_then_evasion() {
        let rb = p(Edition::RedBlue);
        // 100 % → 255; +1 accuracy, +1 evasion: 255 × 150/100 = 382,
        // × 66/100 = 252 (not 255 as with a combined stage of 0).
        assert_eq!(hit_threshold_classic(&rb, 100, 0, 0), 255);
        assert_eq!(hit_threshold_classic(&rb, 100, 1, 1), 252);
        // 70 % → 178; −1 accuracy: 178 × 66/100 = 117.
        assert_eq!(hit_threshold_classic(&rb, 70, -1, 0), 117);
        // Capped at 255 and at least 1.
        assert_eq!(hit_threshold_classic(&rb, 100, 6, 0), 255);
        assert_eq!(hit_threshold_classic(&rb, 1, -6, 6), 1);
        // Gen 2 table: 70 % → 178; +2 evasion: 178 × 60/100 = 106.
        let gs = p(Edition::GoldSilver);
        assert_eq!(hit_threshold_classic(&gs, 70, 0, 2), 106);
        // +1 accuracy, +1 evasion: 255 × 133/100 = 339, × 75/100 = 254.
        assert_eq!(hit_threshold_classic(&gs, 100, 1, 1), 254);
    }

    #[test]
    fn gen3_reference_example() {
        // Widely published worked example: level 78, base stats
        // 108/130/95/80/85/102, IVs 24/12/30/16/23/5, EVs 74/190/91/48/84/23,
        // Adamant → 289/278/193/135/171/171.
        let base = StatBlock {
            hp: 108,
            attack: 130,
            defense: 95,
            sp_attack: 80,
            sp_defense: 85,
            speed: 102,
        };
        let ivs = StatBlock {
            hp: 24,
            attack: 12,
            defense: 30,
            sp_attack: 16,
            sp_defense: 23,
            speed: 5,
        };
        let evs = StatBlock {
            hp: 74,
            attack: 190,
            defense: 91,
            sp_attack: 48,
            sp_defense: 84,
            speed: 23,
        };
        let s = calc_stats(&p(Edition::Emerald), &base, &ivs, &evs, Nature::Adamant, 78);
        assert_eq!(
            s,
            StatBlock {
                hp: 289,
                attack: 278,
                defense: 193,
                sp_attack: 135,
                sp_defense: 171,
                speed: 171
            }
        );
    }

    #[test]
    fn gen12_reference_example() {
        // Gen 1–2 worked example: level 81, base 35/55/30/50(special)/90 speed,
        // DVs atk 8 def 13 spd 5 spc 9, stat exp 22850/23140/17280/19625/24795
        // → HP 189, Atk 137, Def 101, Spc 128, Spe 190.
        let base = StatBlock {
            hp: 35,
            attack: 55,
            defense: 30,
            sp_attack: 50,
            sp_defense: 50,
            speed: 90,
        };
        let dvs = StatBlock {
            hp: 0,
            attack: 8,
            defense: 13,
            sp_attack: 9,
            sp_defense: 9,
            speed: 5,
        };
        let exp = StatBlock {
            hp: 22850,
            attack: 23140,
            defense: 17280,
            sp_attack: 19625,
            sp_defense: 19625,
            speed: 24795,
        };
        assert_eq!(gen12_hp_dv(&dvs), 7);
        let s = calc_stats(&p(Edition::RedBlue), &base, &dvs, &exp, Nature::Hardy, 81);
        assert_eq!(
            (s.hp, s.attack, s.defense, s.sp_attack, s.speed),
            (189, 137, 101, 128, 190)
        );
        assert_eq!(s.sp_attack, s.sp_defense);
    }

    #[test]
    fn stages() {
        assert_eq!(apply_stage(100, 0), 100);
        assert_eq!(apply_stage(100, 1), 150);
        assert_eq!(apply_stage(100, 6), 400);
        assert_eq!(apply_stage(100, -1), 66);
        assert_eq!(apply_stage(100, -6), 25);
        assert_eq!(accuracy_stage(&p(Edition::Crystal), 1), (133, 100));
        assert_eq!(accuracy_stage(&p(Edition::Crystal), -6), (33, 100));
        assert_eq!(accuracy_stage(&p(Edition::RedBlue), -1), (66, 100));
        assert_eq!(accuracy_stage(&p(Edition::XY), -1), (3, 4));
        assert_eq!(accuracy_stage(&p(Edition::XY), 2), (5, 3));
    }
}
