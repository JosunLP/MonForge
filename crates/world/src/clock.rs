//! In-game clock (concept §8.10): drives time of day for evolutions and
//! future time-dependent encounters. Time advances only through explicit
//! calls (concept §5.2), so the core stays deterministic.

use monforge_domain::TimeOfDay;
use serde::{Deserialize, Serialize};

const HOUR: u64 = 60 * 60 * 1000;
const DAY: u64 = 24 * HOUR;

/// Day of the week (Gen 2+). Day 0 of the game clock is a Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    /// Monday first.
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
}

/// Season (Black/White and Black 2/White 2): each month of 30 game days
/// is one season, starting with spring (concept §8.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];
}

/// Game days per month (one season each).
pub const DAYS_PER_SEASON: u64 = 30;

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

    /// A clock at the given hour of the first `weekday` (day 0 to 6).
    pub fn starting(weekday: Weekday, hour: u8) -> Self {
        let day = Weekday::ALL.iter().position(|w| *w == weekday).unwrap_or(0) as u64;
        Self {
            millis: day * DAY + (u64::from(hour) % 24) * HOUR,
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

    /// Day of the week; day 0 is a Monday.
    pub const fn weekday(self) -> Weekday {
        Weekday::ALL[(self.day() % 7) as usize]
    }

    /// The season: spring for days 0–29, summer for 30–59, and so on.
    pub const fn season(self) -> Season {
        Season::ALL[((self.day() / DAYS_PER_SEASON) % 4) as usize]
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

    #[test]
    fn seasons_change_every_thirty_days() {
        let on = |day: u64| GameClock { millis: day * DAY }.season();
        assert_eq!(on(0), Season::Spring);
        assert_eq!(on(29), Season::Spring);
        assert_eq!(on(30), Season::Summer);
        assert_eq!(on(60), Season::Autumn);
        assert_eq!(on(119), Season::Winter);
        assert_eq!(on(120), Season::Spring);
    }

    #[test]
    fn weekdays_cycle_from_monday() {
        let mut c = GameClock::at_hour(23);
        assert_eq!(c.weekday(), Weekday::Monday);
        c.advance(HOUR, 1);
        assert_eq!(c.weekday(), Weekday::Tuesday);
        c.advance(6 * DAY, 1);
        assert_eq!(c.weekday(), Weekday::Monday);
        c.advance(5 * DAY, 1);
        assert_eq!(c.weekday(), Weekday::Saturday);
        let s = GameClock::starting(Weekday::Friday, 8);
        assert_eq!((s.weekday(), s.hour()), (Weekday::Friday, 8));
    }
}
