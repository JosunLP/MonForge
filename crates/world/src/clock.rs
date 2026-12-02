//! In-game clock (concept §8.10): drives time of day for evolutions and
//! future time-dependent encounters. Time advances only through explicit
//! calls (concept §5.2), so the core stays deterministic.

use monforge_domain::TimeOfDay;
use serde::{Deserialize, Serialize};

const HOUR: u64 = 60 * 60 * 1000;
const DAY: u64 = 24 * HOUR;

/// Game time in milliseconds since midnight of day 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameClock {
    pub millis: u64,
}

impl GameClock {
    /// A clock at the given hour of day 0.
    pub const fn at_hour(hour: u8) -> Self {
        Self {
            millis: (hour as u64 % 24) * HOUR,
        }
    }

    /// Advances by `real_ms` milliseconds of play at `rate` game seconds
    /// per real second (1 = real time).
    pub fn advance(&mut self, real_ms: u64, rate: u32) {
        self.millis = self
            .millis
            .saturating_add(real_ms.saturating_mul(u64::from(rate)));
    }

    pub const fn day(self) -> u64 {
        self.millis / DAY
    }

    pub const fn hour(self) -> u8 {
        ((self.millis % DAY) / HOUR) as u8
    }

    pub const fn minute(self) -> u8 {
        ((self.millis % HOUR) / 60_000) as u8
    }

    pub const fn time_of_day(self) -> TimeOfDay {
        TimeOfDay::from_hour(self.hour())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_at_the_given_rate() {
        let mut c = GameClock::at_hour(17);
        assert_eq!(c.time_of_day(), TimeOfDay::Day);
        // One real minute at 60× is one game hour.
        c.advance(60_000, 60);
        assert_eq!((c.hour(), c.minute()), (18, 0));
        assert_eq!(c.time_of_day(), TimeOfDay::Night);
        c.advance(6 * 60_000 + 30_000, 60);
        assert_eq!((c.day(), c.hour(), c.minute()), (1, 0, 30));
        // Real time.
        let mut r = GameClock::at_hour(9);
        r.advance(3_600_000, 1);
        assert_eq!(r.hour(), 10);
    }
}
