//! # MonForge Rules
//!
//! Deterministic rule calculations parameterised by an edition-based
//! [`RuleProfile`] (concept §5.2, §7.1).
//!
//! All rule arithmetic is integer arithmetic with explicit rounding. Nothing
//! here depends on frame rate, wall-clock time or floating point.

pub mod capture;
pub mod damage;
pub mod escape;
pub mod evolution;
pub mod experience;
pub mod factory;
pub mod profile;
pub mod rng;
pub mod stats;
pub mod typechart;

pub use profile::{Compatibility, CritStages, Edition, Generation, RuleProfile};
pub use rng::Rng;
pub use typechart::Effectiveness;

/// Integer square root (floor).
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

#[cfg(test)]
mod tests {
    #[test]
    fn isqrt_exact() {
        for n in 0..10_000u64 {
            let r = super::isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "n={n}");
        }
        assert_eq!(super::isqrt(u64::MAX), 4_294_967_295);
    }
}
