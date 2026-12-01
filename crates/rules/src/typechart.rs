//! Type effectiveness tables per generation.

use crate::{Generation, RuleProfile};
use monforge_domain::Type;
use serde::{Deserialize, Serialize};

/// Combined type effectiveness in quarters: 0 = immune, 1 = ¼×, 2 = ½×,
/// 4 = 1×, 8 = 2×, 16 = 4×.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Effectiveness(pub u8);

impl Effectiveness {
    pub const IMMUNE: Self = Self(0);
    pub const NEUTRAL: Self = Self(4);

    pub fn is_immune(self) -> bool {
        self.0 == 0
    }
    pub fn is_super_effective(self) -> bool {
        self.0 > 4
    }
    pub fn is_not_very_effective(self) -> bool {
        self.0 > 0 && self.0 < 4
    }
    /// Applies the multiplier to a damage value, flooring.
    pub fn apply(self, damage: u32) -> u32 {
        damage * u32::from(self.0) / 4
    }
}

/// Single matchup in halves: 0, 1 (½×), 2 (1×), 4 (2×).
pub fn matchup(generation: Generation, attack: Type, defend: Type) -> u8 {
    use Type::*;
    let g = generation.number();

    // Generation-specific overrides first.
    if g == 1 {
        match (attack, defend) {
            (Bug, Poison) | (Poison, Bug) => return 4,
            (Ghost, Psychic) => return 0,
            (Ice, Fire) => return 2,
            _ => {}
        }
    }
    if g <= 5 && matches!((attack, defend), (Ghost | Dark, Steel)) {
        return 1;
    }

    let (double, half, immune): (&[Type], &[Type], &[Type]) = match attack {
        Normal => (&[], &[Rock, Steel], &[Ghost]),
        Fire => (&[Grass, Ice, Bug, Steel], &[Fire, Water, Rock, Dragon], &[]),
        Water => (&[Fire, Ground, Rock], &[Water, Grass, Dragon], &[]),
        Electric => (&[Water, Flying], &[Electric, Grass, Dragon], &[Ground]),
        Grass => (
            &[Water, Ground, Rock],
            &[Fire, Grass, Poison, Flying, Bug, Dragon, Steel],
            &[],
        ),
        Ice => (
            &[Grass, Ground, Flying, Dragon],
            &[Fire, Water, Ice, Steel],
            &[],
        ),
        Fighting => (
            &[Normal, Ice, Rock, Dark, Steel],
            &[Poison, Flying, Psychic, Bug, Fairy],
            &[Ghost],
        ),
        Poison => (&[Grass, Fairy], &[Poison, Ground, Rock, Ghost], &[Steel]),
        Ground => (
            &[Fire, Electric, Poison, Rock, Steel],
            &[Grass, Bug],
            &[Flying],
        ),
        Flying => (&[Grass, Fighting, Bug], &[Electric, Rock, Steel], &[]),
        Psychic => (&[Fighting, Poison], &[Psychic, Steel], &[Dark]),
        Bug => (
            &[Grass, Psychic, Dark],
            &[Fire, Fighting, Poison, Flying, Ghost, Steel, Fairy],
            &[],
        ),
        Rock => (&[Fire, Ice, Flying, Bug], &[Fighting, Ground, Steel], &[]),
        Ghost => (&[Psychic, Ghost], &[Dark], &[Normal]),
        Dragon => (&[Dragon], &[Steel], &[Fairy]),
        Dark => (&[Psychic, Ghost], &[Fighting, Dark, Fairy], &[]),
        Steel => (&[Ice, Rock, Fairy], &[Fire, Water, Electric, Steel], &[]),
        Fairy => (&[Fighting, Dragon, Dark], &[Fire, Poison, Steel], &[]),
    };
    if immune.contains(&defend) {
        0
    } else if double.contains(&defend) {
        4
    } else if half.contains(&defend) {
        1
    } else {
        2
    }
}

/// Effectiveness of an attacking type against a (one- or two-typed)
/// defender under the given profile.
pub fn effectiveness(profile: &RuleProfile, attack: Type, defender: &[Type]) -> Effectiveness {
    let g = profile.generation();
    let mut quarters: u32 = 4;
    for (i, d) in defender.iter().take(2).enumerate() {
        if i == 1 && defender[0] == *d {
            continue;
        }
        quarters = quarters * u32::from(matchup(g, attack, *d)) / 2;
    }
    Effectiveness(quarters as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Compatibility, Edition};
    use Type::*;

    fn p(e: Edition) -> RuleProfile {
        RuleProfile::new(e, Compatibility::EditionAccurate)
    }

    #[test]
    fn gen6_chart_sanity() {
        let xy = p(Edition::XY);
        assert_eq!(effectiveness(&xy, Water, &[Fire]), Effectiveness(8));
        assert_eq!(effectiveness(&xy, Ground, &[Flying]), Effectiveness::IMMUNE);
        assert_eq!(
            effectiveness(&xy, Ice, &[Dragon, Flying]),
            Effectiveness(16)
        );
        assert_eq!(effectiveness(&xy, Fire, &[Water, Rock]), Effectiveness(1));
        assert_eq!(effectiveness(&xy, Dragon, &[Fairy]), Effectiveness::IMMUNE);
        assert_eq!(effectiveness(&xy, Ghost, &[Steel]), Effectiveness::NEUTRAL);
        assert_eq!(effectiveness(&xy, Dark, &[Steel]), Effectiveness::NEUTRAL);
    }

    #[test]
    fn gen2_to_5_steel_resists_ghost_and_dark() {
        let bw = p(Edition::BlackWhite);
        assert_eq!(effectiveness(&bw, Ghost, &[Steel]), Effectiveness(2));
        assert_eq!(effectiveness(&bw, Dark, &[Steel]), Effectiveness(2));
    }

    #[test]
    fn gen1_differences() {
        let rb = p(Edition::RedBlue);
        assert_eq!(effectiveness(&rb, Ghost, &[Psychic]), Effectiveness::IMMUNE);
        assert_eq!(effectiveness(&rb, Bug, &[Poison]), Effectiveness(8));
        assert_eq!(effectiveness(&rb, Poison, &[Bug]), Effectiveness(8));
        assert_eq!(effectiveness(&rb, Ice, &[Fire]), Effectiveness::NEUTRAL);
        let gs = p(Edition::GoldSilver);
        assert_eq!(effectiveness(&gs, Ghost, &[Psychic]), Effectiveness(8));
        assert_eq!(effectiveness(&gs, Bug, &[Poison]), Effectiveness(2));
    }

    #[test]
    fn chart_counts_match_gen6_reference() {
        // The gen 6 chart has 51 super-effective, 61 resisted and 8 immune
        // single-type matchups.
        let mut counts = [0usize; 5];
        for a in Type::ALL {
            for d in Type::ALL {
                counts[usize::from(matchup(Generation::Gen6, a, d))] += 1;
            }
        }
        assert_eq!((counts[4], counts[1], counts[0]), (51, 61, 8));
    }
}
