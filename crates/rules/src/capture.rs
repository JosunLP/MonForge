//! Capture calculation (concept §8.6).
//!
//! Implemented: the gen 3–4 shake formula, used for gen 3–6 profiles.
//! Open (see feature register `CAP-*`): gen 1 and gen 2 algorithms, gen 5
//! grass/dex modifiers and critical captures.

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureResult {
    pub caught: bool,
    /// Number of shakes shown before breaking free (0–3), or 3 when caught.
    pub shakes: u8,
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

/// Shake threshold `b` for the gen 3–4 formula.
pub fn shake_threshold(a: u32) -> u32 {
    if a >= 255 {
        return 65536;
    }
    let inner = 16_711_680 / u64::from(a.max(1));
    (1_048_560 / isqrt(isqrt(inner)).max(1)) as u32
}

pub fn attempt_capture(
    profile: &RuleProfile,
    input: &CaptureInput,
    rng: &mut Rng,
) -> Result<CaptureResult, CaptureError> {
    if profile.gen_no() < 3 {
        return Err(CaptureError::Unsupported(profile.gen_no()));
    }
    let a = modified_rate(input);
    if a >= 255 {
        return Ok(CaptureResult {
            caught: true,
            shakes: 3,
        });
    }
    let b = shake_threshold(a);
    for shakes in 0..4u8 {
        if u32::from(rng.next_u16()) >= b {
            return Ok(CaptureResult {
                caught: false,
                shakes: shakes.min(3),
            });
        }
    }
    Ok(CaptureResult {
        caught: true,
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
        };
        assert_eq!(modified_rate(&i), 15);
        let low = CaptureInput {
            current_hp: 1,
            status: Some(NonVolatileStatus::Sleep),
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
        };
        let mut rng = Rng::from_seed(99);
        let caught = (0..20_000)
            .filter(|_| attempt_capture(&xy, &i, &mut rng).unwrap().caught)
            .count();
        // Expected probability ≈ 6.0 %.
        assert!((900..1500).contains(&caught), "caught {caught}");
    }

    #[test]
    fn gen12_reports_unsupported() {
        let rb = RuleProfile::new(Edition::RedBlue, Compatibility::EditionAccurate);
        let i = CaptureInput {
            max_hp: 1,
            current_hp: 1,
            catch_rate: 1,
            ball_modifier: 4096,
            status: None,
        };
        assert_eq!(
            attempt_capture(&rb, &i, &mut Rng::from_seed(0)),
            Err(CaptureError::Unsupported(1))
        );
    }
}
