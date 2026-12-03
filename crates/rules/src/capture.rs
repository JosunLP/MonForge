//! Capture calculation (concept §8.6).
//!
//! Implemented: the gen 1 algorithm (ball-specific random ranges and HP
//! factor), the gen 2 algorithm (including its status bonus that only
//! counts sleep and freeze) and the gen 3–4 shake formula, used for gen
//! 3–6 profiles with the gen 5+ sleep/freeze multiplier of 2.5.
//! Gen 5+ critical captures depend on the number of species caught.
//! Open (see feature register `CAP-*`): gen 5 grass modifier.

use crate::{Rng, RuleProfile, isqrt};
use monforge_domain::NonVolatileStatus;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureInput {
    pub max_hp: u16,
    pub current_hp: u16,
    pub catch_rate: u8,
    /// Ball multiplier in 4096ths (4096 = 1×).
    pub ball_modifier: u32,
    pub status: Option<NonVolatileStatus>,
    /// Species the player has caught (gen 5+ critical captures).
    pub caught_species: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureResult {
    pub caught: bool,
    /// Number of shakes shown before breaking free (0–3), or 3 when caught.
    pub shakes: u8,
    /// A critical capture (gen 5+): one shake check decides.
    #[serde(default)]
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CaptureError {
    #[error("capture is not yet implemented for generation {0}")]
    Unsupported(u8),
}

/// Modified catch rate `a` (gen 3+), capped at 255.
pub fn modified_rate(i: &CaptureInput) -> u32 {
    let max = u64::from(i.max_hp.max(1));
    let cur = u64::from(i.current_hp.min(i.max_hp));
    let mut a = (3 * max - 2 * cur) * u64::from(i.catch_rate) * u64::from(i.ball_modifier)
        / 4096
        / (3 * max);
    a = match i.status {
        Some(NonVolatileStatus::Sleep | NonVolatileStatus::Freeze) => a * 2,
        Some(_) => a * 3 / 2,
        None => a,
    };
    a.clamp(1, 255) as u32
}

/// Gen 5+ variant of [`modified_rate`]: sleep and freeze multiply by 2.5.
fn modified_rate_gen5(i: &CaptureInput) -> u32 {
    let max = u64::from(i.max_hp.max(1));
    let cur = u64::from(i.current_hp.min(i.max_hp));
    let mut a = (3 * max - 2 * cur) * u64::from(i.catch_rate) * u64::from(i.ball_modifier)
        / 4096
        / (3 * max);
    a = match i.status {
        Some(NonVolatileStatus::Sleep | NonVolatileStatus::Freeze) => a * 5 / 2,
        Some(_) => a * 3 / 2,
        None => a,
    };
    a.clamp(1, 255) as u32
}

/// Ball classes of the gen 1 algorithm, derived from the ball modifier:
/// 1× = basic ball, ≥ 1.5× = great ball, ≥ 2× = ultra ball.
/// Returns (upper bound of the first random number, HP-factor divisor,
/// shake divisor).
fn gen1_ball(modifier: u32) -> (u32, u32, u32) {
    if modifier >= 8192 {
        (150, 12, 150)
    } else if modifier >= 6144 {
        (200, 8, 200)
    } else {
        (255, 12, 255)
    }
}

/// Gen 1 capture (Red/Blue/Yellow).
fn capture_gen1(i: &CaptureInput, rng: &mut Rng) -> CaptureResult {
    let (r1_max, hp_div, shake_div) = gen1_ball(i.ball_modifier);
    let status_value: u32 = match i.status {
        Some(NonVolatileStatus::Sleep | NonVolatileStatus::Freeze) => 25,
        Some(_) => 12,
        None => 0,
    };
    let max = u32::from(i.max_hp.max(1));
    let cur = u32::from(i.current_hp.min(i.max_hp));
    let f = ((max * 255 / hp_div) / (cur / 4).max(1)).min(255);
    let r1 = rng.below(r1_max + 1);
    let caught = if r1 < status_value {
        true
    } else if r1 - status_value > u32::from(i.catch_rate) {
        false
    } else {
        rng.below(256) <= f
    };
    if caught {
        return CaptureResult {
            caught: true,
            critical: false,
            shakes: 3,
        };
    }
    // Shake animation: W from the catch rate, X adds the HP factor and a
    // status bonus.
    let w = u32::from(i.catch_rate) * 100 / shake_div;
    let shakes = if w > 255 {
        3
    } else {
        let bonus = match i.status {
            Some(NonVolatileStatus::Sleep | NonVolatileStatus::Freeze) => 10,
            Some(_) => 5,
            None => 0,
        };
        shakes_from(w * f / 255 + bonus)
    };
    CaptureResult {
        caught: false,
        critical: false,
        shakes,
    }
}

/// Gen 1 shake thresholds.
fn shakes_from(x: u32) -> u8 {
    match x {
        0..10 => 0,
        10..30 => 1,
        30..70 => 2,
        _ => 3,
    }
}

/// Gen 2 capture (Gold/Silver/Crystal). HP values are reduced to a byte
/// as in the original; the status bonus only applies to sleep and freeze.
fn capture_gen2(i: &CaptureInput, rng: &mut Rng) -> CaptureResult {
    let rate = (u32::from(i.catch_rate) * i.ball_modifier / 4096).clamp(1, 255);
    let mut max3 = 3 * u32::from(i.max_hp.max(1));
    let mut cur2 = 2 * u32::from(i.current_hp.min(i.max_hp));
    if max3 > 255 {
        max3 /= 4;
        cur2 /= 4;
    }
    let mut a = (max3.saturating_sub(cur2) * rate / max3.max(1)).max(1);
    if matches!(
        i.status,
        Some(NonVolatileStatus::Sleep | NonVolatileStatus::Freeze)
    ) {
        a += 10;
    }
    let a = a.min(255);
    let caught = rng.below(256) <= a;
    CaptureResult {
        caught,
        critical: false,
        shakes: if caught { 3 } else { shakes_from(a) },
    }
}

/// Shake threshold `b` for the gen 3–4 formula.
pub fn shake_threshold(a: u32) -> u32 {
    if a >= 255 {
        return 65536;
    }
    let inner = 16_711_680 / u64::from(a.max(1));
    (1_048_560 / isqrt(isqrt(inner)).max(1)) as u32
}

/// Chance of a critical capture out of 256 (gen 5+): the modified catch
/// rate `a` times a factor for the species caught so far (more than 600:
/// 2.5, 450: 2, 300: 1.5, 150: 1, 30: 0.5, otherwise 0), divided by 6.
/// Earlier generations have no critical captures.
pub fn critical_capture_chance(profile: &RuleProfile, a: u32, caught_species: u16) -> u32 {
    if profile.gen_no() < 5 {
        return 0;
    }
    // Factor in halves.
    let halves = match caught_species {
        601.. => 5,
        451..=600 => 4,
        301..=450 => 3,
        151..=300 => 2,
        31..=150 => 1,
        _ => 0,
    };
    a.min(255) * halves / 12
}

pub fn attempt_capture(
    profile: &RuleProfile,
    input: &CaptureInput,
    rng: &mut Rng,
) -> Result<CaptureResult, CaptureError> {
    match profile.gen_no() {
        1 => return Ok(capture_gen1(input, rng)),
        2 => return Ok(capture_gen2(input, rng)),
        _ => {}
    }
    let a = if profile.gen_no() >= 5 {
        modified_rate_gen5(input)
    } else {
        modified_rate(input)
    };
    if a >= 255 {
        return Ok(CaptureResult {
            caught: true,
            critical: false,
            shakes: 3,
        });
    }
    let b = shake_threshold(a);
    let critical = critical_capture_chance(profile, a, input.caught_species);
    if critical > 0 && rng.below(256) < critical {
        let caught = u32::from(rng.next_u16()) < b;
        return Ok(CaptureResult {
            caught,
            shakes: u8::from(caught),
            critical: true,
        });
    }
    for shakes in 0..4u8 {
        if u32::from(rng.next_u16()) >= b {
            return Ok(CaptureResult {
                caught: false,
                critical: false,
                shakes: shakes.min(3),
            });
        }
    }
    Ok(CaptureResult {
        caught: true,
        critical: false,
        shakes: 3,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};

    #[test]
    fn full_hp_rate_45() {
        let i = CaptureInput {
            max_hp: 100,
            current_hp: 100,
            catch_rate: 45,
            ball_modifier: 4096,
            status: None,
            caught_species: 0,
        };
        assert_eq!(modified_rate(&i), 15);
        let low = CaptureInput {
            current_hp: 1,
            status: Some(NonVolatileStatus::Sleep),
            caught_species: 0,
            ..i
        };
        assert!(modified_rate(&low) > 80);
    }

    #[test]
    fn guaranteed_capture() {
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        let i = CaptureInput {
            max_hp: 50,
            current_hp: 1,
            catch_rate: 255,
            ball_modifier: 4096 * 2,
            status: None,
            caught_species: 0,
        };
        let r = attempt_capture(&xy, &i, &mut Rng::from_seed(0)).unwrap();
        assert!(r.caught);
    }

    #[test]
    fn capture_rate_statistics() {
        // a = 15 → p ≈ (b/65536)^4 with b = 1048560 / 4th-root(16711680/15).
        let xy = RuleProfile::new(Edition::XY, Compatibility::EditionAccurate);
        let i = CaptureInput {
            max_hp: 100,
            current_hp: 100,
            catch_rate: 45,
            ball_modifier: 4096,
            status: None,
            caught_species: 0,
        };
        let mut rng = Rng::from_seed(99);
        let caught = (0..20_000)
            .filter(|_| attempt_capture(&xy, &i, &mut rng).unwrap().caught)
            .count();
        // Expected probability ≈ 6.0 %.
        assert!((900..1500).contains(&caught), "caught {caught}");
    }

    fn input(max: u16, cur: u16, rate: u8, ball: u32) -> CaptureInput {
        CaptureInput {
            max_hp: max,
            current_hp: cur,
            catch_rate: rate,
            ball_modifier: ball,
            status: None,
            caught_species: 0,
        }
    }

    fn rate_of(profile: &RuleProfile, i: &CaptureInput, n: u32) -> u32 {
        let mut rng = Rng::from_seed(7);
        (0..n)
            .filter(|_| attempt_capture(profile, i, &mut rng).unwrap().caught)
            .count() as u32
    }

    #[test]
    fn gen1_follows_the_ball_ranges_and_hp_factor() {
        let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
        // Rate 45, full HP 100, basic ball: f = (100*255/12)/25 = 2125/25
        // = 85. P = P(R1 <= 45) * P(R2 <= 85) = 46/256 * 86/256 ≈ 6.0 %.
        let full = input(100, 100, 45, 4096);
        let n = rate_of(&rb, &full, 20_000);
        assert!((1000..1450).contains(&n), "{n}");
        // Ultra ball: R1 in 0..=150 → 46/151 * 86/256 ≈ 10.2 %.
        let ultra = rate_of(&rb, &input(100, 100, 45, 8192), 20_000);
        assert!((1800..2300).contains(&ultra), "{ultra}");
        // Asleep: R1 < 25 always catches, R1 in 25..=70 checks the HP
        // factor: 25/256 + 46/256 * 86/256 ≈ 15.8 %.
        let asleep = CaptureInput {
            status: Some(NonVolatileStatus::Sleep),
            caught_species: 0,
            ..full
        };
        let s = rate_of(&rb, &asleep, 20_000);
        assert!((2900..3400).contains(&s), "{s}");
        // Shakes for a miss: W = 45*100/255 = 17, X = 17*85/255 = 5 → 0.
        let mut rng = Rng::from_seed(1);
        let miss = (0..50)
            .map(|_| attempt_capture(&rb, &full, &mut rng).unwrap())
            .find(|r| !r.caught)
            .unwrap();
        assert_eq!(miss.shakes, 0);
    }

    #[test]
    fn gen2_uses_byte_hp_and_only_rewards_sleep_and_freeze() {
        let gs = RuleProfile::new(Edition::GoldSilver, Compatibility::EditionAccurate);
        // Max 100 → 3M = 300 > 255: 75 and 2H/4 = 50 → a = 25*45/75 = 15.
        // P = 16/256 = 6.25 %.
        let full = input(100, 100, 45, 4096);
        let n = rate_of(&gs, &full, 20_000);
        assert!((1050..1450).contains(&n), "{n}");
        // Paralysis gives nothing (original bug), sleep +10 → 26/256.
        let para = CaptureInput {
            status: Some(NonVolatileStatus::Paralysis),
            caught_species: 0,
            ..full
        };
        let p = rate_of(&gs, &para, 20_000);
        assert!((1050..1450).contains(&p), "{p}");
        let sleep = CaptureInput {
            status: Some(NonVolatileStatus::Sleep),
            caught_species: 0,
            ..full
        };
        let s = rate_of(&gs, &sleep, 20_000);
        assert!((1800..2250).contains(&s), "{s}");
    }

    #[test]
    fn critical_captures_need_gen5_and_caught_species() {
        let gen4 = RuleProfile::new(Edition::Platinum, Compatibility::Modernized);
        let gen5 = RuleProfile::new(Edition::BlackWhite, Compatibility::Modernized);
        assert_eq!(critical_capture_chance(&gen4, 120, 700), 0);
        assert_eq!(critical_capture_chance(&gen5, 120, 30), 0);
        // 120 × 0.5 / 6 = 10, 120 × 1 / 6 = 20, 120 × 2.5 / 6 = 50.
        assert_eq!(critical_capture_chance(&gen5, 120, 31), 10);
        assert_eq!(critical_capture_chance(&gen5, 120, 151), 20);
        assert_eq!(critical_capture_chance(&gen5, 120, 601), 50);
        // Capped at a = 255: 255 × 2 / 6 = 85.
        assert_eq!(critical_capture_chance(&gen5, 300, 500), 85);
    }

    #[test]
    fn critical_captures_show_one_shake() {
        let gen5 = RuleProfile::new(Edition::BlackWhite, Compatibility::Modernized);
        let mut i = input(100, 50, 120, 4096);
        i.caught_species = 649;
        let mut rng = Rng::from_seed(5);
        let results: Vec<CaptureResult> = (0..4000)
            .map(|_| attempt_capture(&gen5, &i, &mut rng).unwrap())
            .collect();
        let critical: Vec<_> = results.iter().filter(|r| r.critical).collect();
        // Chance a = 100: 100 × 2.5 / 6 = 41 of 256 ≈ 16 %.
        let a = modified_rate_gen5(&i);
        assert_eq!(critical_capture_chance(&gen5, a, 649), a * 5 / 12);
        let expected = 4000 * (a * 5 / 12) / 256;
        let n = critical.len() as u32;
        assert!(
            n * 10 > expected * 8 && n * 10 < expected * 12,
            "{n} vs {expected}"
        );
        assert!(critical.iter().all(|r| r.shakes == u8::from(r.caught)));
        // One shake check catches far more often than four.
        let crit_rate = critical.iter().filter(|r| r.caught).count() * 100 / critical.len();
        let normal: Vec<_> = results.iter().filter(|r| !r.critical).collect();
        let normal_rate = normal.iter().filter(|r| r.caught).count() * 100 / normal.len();
        assert!(crit_rate > normal_rate + 10, "{crit_rate} vs {normal_rate}");
        // Without caught species the random stream is unchanged.
        i.caught_species = 0;
        let (mut r1, mut r2) = (Rng::from_seed(9), Rng::from_seed(9));
        let with = attempt_capture(&gen5, &i, &mut r1).unwrap();
        i.caught_species = 30;
        assert_eq!(attempt_capture(&gen5, &i, &mut r2).unwrap(), with);
    }

    #[test]
    fn gen5_sleep_multiplier_is_two_and_a_half() {
        let i = CaptureInput {
            status: Some(NonVolatileStatus::Sleep),
            caught_species: 0,
            ..input(100, 100, 45, 4096)
        };
        // a = 15 before status; gen 3–4: 30, gen 5+: 37.
        assert_eq!(modified_rate(&i), 30);
        assert_eq!(modified_rate_gen5(&i), 37);
    }
}
