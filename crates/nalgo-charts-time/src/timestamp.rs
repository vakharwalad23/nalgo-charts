use crate::{DAY_MS, Date};

const FIRST: i64 = Date::MIN.epoch_days() as i64 * DAY_MS;
const LAST: i64 = (Date::MAX.epoch_days() as i64 + 1) * DAY_MS - 1;

/// A moment in whole milliseconds since 1970-01-01 00:00 UTC, from year 0 to 9999.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    /// The last moment of the year 9999.
    pub const MAX: Self = Self(LAST);

    /// A moment from milliseconds since the epoch, or `None` outside the years 0 to 9999.
    pub fn from_ms(ms: i64) -> Option<Self> {
        (FIRST..=LAST).contains(&ms).then_some(Self(ms))
    }

    /// Milliseconds since the epoch.
    pub const fn ms(self) -> i64 {
        self.0
    }

    /// Whole seconds since the epoch, rounded down.
    pub const fn seconds(self) -> i64 {
        self.0.div_euclid(1_000)
    }

    /// The moment `seconds` later, stopping at the first and the last one.
    pub fn plus_seconds(self, seconds: i64) -> Self {
        self.plus_ms(seconds.saturating_mul(1_000))
    }

    /// The moment `ms` later, stopping at the first and the last one.
    pub fn plus_ms(self, ms: i64) -> Self {
        Self(self.0.saturating_add(ms).clamp(FIRST, LAST))
    }

    /// Whole seconds from `earlier` to this moment, towards zero.
    pub const fn seconds_since(self, earlier: Self) -> i64 {
        (self.0 - earlier.0) / 1_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_stop_at_both_ends() {
        let last = Timestamp::from_ms(LAST).unwrap();
        assert_eq!(last.plus_ms(1), last);
        assert_eq!(last.plus_seconds(i64::MAX), last);
        assert_eq!(last.plus_seconds(i64::MIN).ms(), FIRST);
        assert_eq!(Timestamp::from_ms(LAST + 1), None);
        assert_eq!(Timestamp::from_ms(i64::MIN), None);
    }

    #[test]
    fn seconds_round_down_and_differences_towards_zero() {
        let at = |ms| Timestamp::from_ms(ms).unwrap();
        assert_eq!(at(-1).seconds(), -1);
        assert_eq!(at(1_999).seconds(), 1);
        assert_eq!(at(500).seconds_since(at(1_900)), -1);
    }
}
