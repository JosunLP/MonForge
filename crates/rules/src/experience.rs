//! Growth curves and experience yield.

use crate::{RuleProfile, isqrt};
use monforge_domain::GrowthRate;

/// Total experience required to reach `level` (1–100).
pub fn exp_for_level(rate: GrowthRate, level: u8) -> u32 {
    let n = i64::from(level.clamp(1, 100));
    if n == 1 {
        return 0;
    }
    let n3 = n * n * n;
    let v = match rate {
        GrowthRate::Fast => 4 * n3 / 5,
        GrowthRate::MediumFast => n3,
        GrowthRate::MediumSlow => 6 * n3 / 5 - 15 * n * n + 100 * n - 140,
        GrowthRate::Slow => 5 * n3 / 4,
        GrowthRate::Erratic => match n {
            ..50 => n3 * (100 - n) / 50,
            50..68 => n3 * (150 - n) / 100,
            68..98 => n3 * ((1911 - 10 * n) / 3) / 500,
            _ => n3 * (160 - n) / 100,
        },
        GrowthRate::Fluctuating => match n {
            ..15 => n3 * ((n + 1) / 3 + 24) / 50,
            15..36 => n3 * (n + 14) / 50,
            _ => n3 * (n / 2 + 32) / 50,
        },
    };
    v.max(0) as u32
}

/// Level corresponding to a total experience value.
pub fn level_for_exp(rate: GrowthRate, exp: u32) -> u8 {
    let mut level = 1;
    while level < 100 && exp_for_level(rate, level + 1) <= exp {
        level += 1;
    }
    level
}

/// Experience gained for defeating a creature.
///
/// * `base_exp`: defeated species' base experience yield
/// * `foe_level`, `own_level`: levels of defeated and receiving creature
/// * `trainer_battle`: ×1.5 in trainer battles
/// * `participants`: number of creatures sharing the experience
///
/// Gen 5 uses the level-scaled formula `(2L+10)^2.5 / (L+Lp+10)^2.5`, which is
/// evaluated with 20-bit fixed-point integer square roots for determinism.
pub fn exp_yield(
    profile: &RuleProfile,
    base_exp: u16,
    foe_level: u8,
    own_level: u8,
    trainer_battle: bool,
    participants: u8,
) -> u32 {
    let b = u64::from(base_exp);
    let l = u64::from(foe_level);
    let s = u64::from(participants.max(1));
    let a_num: u64 = if trainer_battle { 3 } else { 2 };
    if profile.gen_no() == 5 {
        let lp = u64::from(own_level);
        let x = (a_num * b * l / 2) / 5 / s;
        let num = 2 * l + 10;
        let den = l + lp + 10;
        // ratio^2.5 = ratio^2 * sqrt(ratio)
        let sqrt_ratio_fp = isqrt((num << 40) / den); // ×2^20
        let scaled = (x * num * num * sqrt_ratio_fp / (den * den)) >> 20;
        (scaled + 1) as u32
    } else {
        (a_num * b * l / 2 / 7 / s) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};

    #[test]
    fn level_100_totals() {
        assert_eq!(exp_for_level(GrowthRate::Erratic, 100), 600_000);
        assert_eq!(exp_for_level(GrowthRate::Fast, 100), 800_000);
        assert_eq!(exp_for_level(GrowthRate::MediumFast, 100), 1_000_000);
        assert_eq!(exp_for_level(GrowthRate::MediumSlow, 100), 1_059_860);
        assert_eq!(exp_for_level(GrowthRate::Slow, 100), 1_250_000);
        assert_eq!(exp_for_level(GrowthRate::Fluctuating, 100), 1_640_000);
    }

    #[test]
    fn curves_are_monotonic() {
        for rate in [
            GrowthRate::Erratic,
            GrowthRate::Fast,
            GrowthRate::MediumFast,
            GrowthRate::MediumSlow,
            GrowthRate::Slow,
            GrowthRate::Fluctuating,
        ] {
            for lv in 1..100 {
                assert!(
                    exp_for_level(rate, lv) < exp_for_level(rate, lv + 1),
                    "{rate:?} {lv}"
                );
            }
            assert_eq!(level_for_exp(rate, exp_for_level(rate, 37)), 37);
        }
    }

    #[test]
    fn yield_flat_formula() {
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        // 64 base, level 10, wild: 64*10/7 = 91
        assert_eq!(exp_yield(&xy, 64, 10, 5, false, 1), 91);
        assert_eq!(exp_yield(&xy, 64, 10, 5, true, 1), 137);
    }

    #[test]
    fn yield_gen5_scales_with_level_gap() {
        let bw = RuleProfile::new(Edition::BlackWhite, Compatibility::EditionAccurate);
        let low = exp_yield(&bw, 64, 10, 5, false, 1);
        let high = exp_yield(&bw, 64, 10, 50, false, 1);
        assert!(low > high);
        // Equal levels: ratio 1 → floor(64*10/5)+1 = 129
        assert_eq!(exp_yield(&bw, 64, 10, 10, false, 1), 129);
    }
}
