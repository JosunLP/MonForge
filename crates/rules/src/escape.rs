//! Escaping from wild battles (concept §8.3).

use crate::RuleProfile;

/// Outcome of the escape formula before the random roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    /// Escapes without a roll.
    Certain,
    /// Escapes when a random number in `0..256` is below the value.
    Chance(u32),
}

/// Escape check for the `attempts`-th try (counting the current one) of
/// a creature with speed `own` against the fastest opponent `foe`.
///
/// - Gen 1–2: `F = own × 32 / ((foe / 4) mod 256) + 30 × attempts`; a
///   divisor of 0 or `F > 255` always escapes.
/// - Gen 3+: faster or equal always escapes, otherwise
///   `F = (own × 128 / foe + 30 × attempts) mod 256`.
pub fn escape(profile: &RuleProfile, own: u32, foe: u32, attempts: u32) -> Escape {
    if profile.gen_no() <= 2 {
        let divisor = (foe / 4) % 256;
        if divisor == 0 {
            return Escape::Certain;
        }
        let f = own * 32 / divisor + 30 * attempts;
        if f > 255 {
            Escape::Certain
        } else {
            Escape::Chance(f)
        }
    } else if own >= foe {
        Escape::Certain
    } else {
        Escape::Chance((own * 128 / foe.max(1) + 30 * attempts) % 256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};

    fn p(e: Edition) -> RuleProfile {
        RuleProfile::new(e, Compatibility::EditionAccurate)
    }

    #[test]
    fn generation_one_and_two_use_the_quarter_speed_divisor() {
        let rb = p(Edition::RedBlue);
        // own 50, foe 100: 50 × 32 / 25 + 30 = 94.
        assert_eq!(escape(&rb, 50, 100, 1), Escape::Chance(94));
        // A faster creature is not guaranteed to escape by speed alone:
        // own 120, foe 100 → 120 × 32 / 25 + 30 = 183.
        assert_eq!(escape(&rb, 120, 100, 1), Escape::Chance(183));
        // Very slow foes (speed < 4) and large values always escape.
        assert_eq!(escape(&rb, 10, 3, 1), Escape::Certain);
        assert_eq!(escape(&p(Edition::Crystal), 200, 100, 1), Escape::Certain);
        // foe / 4 wraps at 256: foe 1024 → divisor 0.
        assert_eq!(escape(&rb, 10, 1024, 1), Escape::Certain);
    }

    #[test]
    fn generation_three_plus_escapes_when_faster() {
        let xy = p(Edition::XY);
        assert_eq!(escape(&xy, 100, 100, 1), Escape::Certain);
        // own 50, foe 100: 50 × 128 / 100 + 30 = 94.
        assert_eq!(escape(&xy, 50, 100, 1), Escape::Chance(94));
        // Wraps modulo 256: 99 × 128 / 100 + 30 × 5 = 126 + 150 = 276 → 20.
        assert_eq!(escape(&xy, 99, 100, 5), Escape::Chance(20));
    }
}
