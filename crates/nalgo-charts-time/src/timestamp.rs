use std::fmt;
use std::ops::{Add, AddAssign, Deref, Sub, SubAssign};
use std::str::FromStr;

use jiff::fmt::temporal::DateTimePrinter;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Zoned};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const NANOS_PER_MILLI: i32 = 1_000_000;
const NANOS_PER_MICRO: i32 = 1_000;

/// An instant in UTC, printed in RFC 3339 with whole groups of fractional digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Timestamp(jiff::Timestamp);

impl Timestamp {
    /// The Unix epoch, 1970-01-01T00:00:00Z.
    pub const UNIX_EPOCH: Self = Self(jiff::Timestamp::UNIX_EPOCH);
    /// The earliest instant jiff represents.
    pub const MIN: Self = Self(jiff::Timestamp::MIN);
    /// The latest instant jiff represents.
    pub const MAX: Self = Self(jiff::Timestamp::MAX);

    /// Current time from the operating system clock.
    pub fn now() -> Self {
        Self(jiff::Timestamp::now())
    }

    /// Instant from whole seconds and nanoseconds since the Unix epoch.
    pub fn new(second: i64, nanosecond: i32) -> Result<Self, jiff::Error> {
        jiff::Timestamp::new(second, nanosecond).map(Self)
    }

    /// Instant from whole seconds since the Unix epoch.
    pub fn from_second(second: i64) -> Result<Self, jiff::Error> {
        jiff::Timestamp::from_second(second).map(Self)
    }

    /// Instant from milliseconds since the Unix epoch.
    pub fn from_millisecond(millisecond: i64) -> Result<Self, jiff::Error> {
        jiff::Timestamp::from_millisecond(millisecond).map(Self)
    }

    /// Instant from microseconds since the Unix epoch.
    pub fn from_microsecond(microsecond: i64) -> Result<Self, jiff::Error> {
        jiff::Timestamp::from_microsecond(microsecond).map(Self)
    }

    /// Instant from whole nanoseconds since the Unix epoch; every `i64` value is in range.
    pub fn from_nanos_i64(nanosecond: i64) -> Self {
        jiff::Timestamp::from_nanosecond(i128::from(nanosecond)).map_or(Self::UNIX_EPOCH, Self)
    }

    /// Nanoseconds since the Unix epoch, or `None` outside the years 1677 to 2262.
    pub fn as_nanos_i64(self) -> Option<i64> {
        i64::try_from(self.0.as_nanosecond()).ok()
    }

    /// Instant of a wall clock date and time read in UTC.
    pub fn from_utc_datetime(at: jiff::civil::DateTime) -> Result<Self, jiff::Error> {
        TimeZone::UTC.to_timestamp(at).map(Self)
    }

    /// Instant of a wall clock date and time read in `tz`; a time skipped by a daylight saving
    /// change resolves forward, a repeated one to its earlier instant.
    pub fn from_local(at: jiff::civil::DateTime, tz: &TimeZone) -> Result<Self, jiff::Error> {
        tz.to_ambiguous_timestamp(at).compatible().map(Self)
    }

    /// The jiff timestamp underneath.
    pub fn to_jiff(self) -> jiff::Timestamp {
        self.0
    }

    /// This instant on the wall clock of `tz`.
    pub fn in_tz(self, tz: &TimeZone) -> Zoned {
        self.0.to_zoned(tz.clone())
    }

    /// Calendar date of this instant in `tz`.
    pub fn date_in(self, tz: &TimeZone) -> crate::Date {
        crate::Date::from(tz.to_datetime(self.0).date())
    }

    /// Wall clock date and time of this instant in `tz`.
    pub fn datetime_in(self, tz: &TimeZone) -> jiff::civil::DateTime {
        tz.to_datetime(self.0)
    }

    /// Whole seconds since local midnight on the wall clock of `tz`.
    pub fn seconds_into_day(self, tz: &TimeZone) -> u32 {
        let time = tz.to_datetime(self.0).time();
        let seconds = i32::from(time.hour()) * 3_600 + i32::from(time.minute()) * 60;
        u32::try_from(seconds + i32::from(time.second())).unwrap_or(0)
    }

    /// Calendar date of this instant in UTC.
    pub fn date_utc(self) -> crate::Date {
        self.date_in(&TimeZone::UTC)
    }

    /// Signed time from `earlier` to this instant.
    pub fn since_instant(self, earlier: Self) -> SignedDuration {
        self.0.duration_since(earlier.0)
    }

    /// This instant moved by `by`, or an error past the representable range.
    pub fn checked_add(self, by: SignedDuration) -> Result<Self, jiff::Error> {
        self.0.checked_add(by).map(Self)
    }

    /// This instant moved by `by`, clamped to the representable range.
    pub fn saturating_add(self, by: SignedDuration) -> Self {
        self.0.saturating_add(by).map_or(
            if by.is_negative() {
                Self::MIN
            } else {
                Self::MAX
            },
            Self,
        )
    }

    /// This instant moved back by `by`, clamped to the representable range.
    pub fn saturating_sub(self, by: SignedDuration) -> Self {
        self.0.saturating_sub(by).map_or(
            if by.is_negative() {
                Self::MAX
            } else {
                Self::MIN
            },
            Self,
        )
    }

    /// This instant rounded down to a whole multiple of `step` since the Unix epoch; a step that
    /// is not positive leaves it as it is.
    pub fn truncate_to(self, step: SignedDuration) -> Self {
        let step = step.as_nanos();
        if step <= 0 {
            return self;
        }
        let nanos = self.0.as_nanosecond();
        let floored = nanos - nanos.rem_euclid(step);
        jiff::Timestamp::from_nanosecond(floored).map_or(self, Self)
    }

    /// This instant with its fraction cut to `digits` decimal places (0 to 9).
    pub fn trunc_subsecs(self, digits: u8) -> Self {
        let step = 10_i64.pow(u32::from(9 - digits.min(9)));
        self.truncate_to(SignedDuration::from_nanos(step))
    }

    /// RFC 3339 text with a fixed number of fractional digits (0 to 9).
    pub fn to_rfc3339_with_precision(self, digits: u8) -> String {
        let mut out = String::new();
        let printer = DateTimePrinter::new().precision(Some(digits.min(9)));
        // Writing into a String cannot fail
        let _ = printer.print_timestamp(&self.0, &mut out);
        out
    }

    fn auto_precision(self) -> u8 {
        let nanos = self.0.subsec_nanosecond();
        if nanos == 0 {
            0
        } else if nanos % NANOS_PER_MILLI == 0 {
            3
        } else if nanos % NANOS_PER_MICRO == 0 {
            6
        } else {
            9
        }
    }
}

impl Deref for Timestamp {
    type Target = jiff::Timestamp;

    fn deref(&self) -> &jiff::Timestamp {
        &self.0
    }
}

impl From<jiff::Timestamp> for Timestamp {
    fn from(value: jiff::Timestamp) -> Self {
        Self(value)
    }
}

impl From<Timestamp> for jiff::Timestamp {
    fn from(value: Timestamp) -> Self {
        value.0
    }
}

impl From<&Zoned> for Timestamp {
    fn from(value: &Zoned) -> Self {
        Self(value.timestamp())
    }
}

impl From<Zoned> for Timestamp {
    fn from(value: Zoned) -> Self {
        Self(value.timestamp())
    }
}

impl TryFrom<std::time::SystemTime> for Timestamp {
    type Error = jiff::Error;

    fn try_from(value: std::time::SystemTime) -> Result<Self, jiff::Error> {
        jiff::Timestamp::try_from(value).map(Self)
    }
}

impl From<Timestamp> for std::time::SystemTime {
    fn from(value: Timestamp) -> Self {
        std::time::SystemTime::from(value.0)
    }
}

impl Add<SignedDuration> for Timestamp {
    type Output = Self;

    fn add(self, rhs: SignedDuration) -> Self {
        Self(self.0 + rhs)
    }
}

impl AddAssign<SignedDuration> for Timestamp {
    fn add_assign(&mut self, rhs: SignedDuration) {
        self.0 += rhs;
    }
}

impl Sub<SignedDuration> for Timestamp {
    type Output = Self;

    fn sub(self, rhs: SignedDuration) -> Self {
        Self(self.0 - rhs)
    }
}

impl SubAssign<SignedDuration> for Timestamp {
    fn sub_assign(&mut self, rhs: SignedDuration) {
        self.0 -= rhs;
    }
}

impl Add<std::time::Duration> for Timestamp {
    type Output = Self;

    fn add(self, rhs: std::time::Duration) -> Self {
        let span = SignedDuration::try_from(rhs).unwrap_or(SignedDuration::MAX);
        self.saturating_add(span)
    }
}

impl Sub<std::time::Duration> for Timestamp {
    type Output = Self;

    fn sub(self, rhs: std::time::Duration) -> Self {
        let span = SignedDuration::try_from(rhs).unwrap_or(SignedDuration::MAX);
        self.saturating_sub(span)
    }
}

impl Sub for Timestamp {
    type Output = SignedDuration;

    fn sub(self, rhs: Self) -> SignedDuration {
        self.0.duration_since(rhs.0)
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_rfc3339_with_precision(self.auto_precision()))
    }
}

impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Timestamp {
    type Err = jiff::Error;

    fn from_str(s: &str) -> Result<Self, jiff::Error> {
        s.parse::<jiff::Timestamp>().map(Self)
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        jiff::Timestamp::deserialize(deserializer).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: i64 = 1_763_725_601;

    fn at(nanos: i32) -> Timestamp {
        Timestamp::new(SECOND, nanos).unwrap()
    }

    #[test]
    fn prints_fraction_in_whole_groups_of_three() {
        assert_eq!(at(0).to_string(), "2025-11-21T11:46:41Z");
        assert_eq!(at(120_000_000).to_string(), "2025-11-21T11:46:41.120Z");
        assert_eq!(at(120_500_000).to_string(), "2025-11-21T11:46:41.120500Z");
        assert_eq!(
            at(120_500_001).to_string(),
            "2025-11-21T11:46:41.120500001Z"
        );
    }

    #[test]
    fn serde_round_trips_through_rfc3339() {
        let t = at(120_000_000);
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(json, "\"2025-11-21T11:46:41.120Z\"");
        assert_eq!(serde_json::from_str::<Timestamp>(&json).unwrap(), t);
        let offset: Timestamp = serde_json::from_str("\"2025-11-21T17:16:41.12+05:30\"").unwrap();
        assert_eq!(offset, t);
    }

    #[test]
    fn subtracting_instants_gives_a_signed_duration() {
        let a = at(0);
        let b = a + SignedDuration::from_mins(5);
        assert_eq!(b - a, SignedDuration::from_mins(5));
        assert_eq!(a - b, SignedDuration::from_mins(-5));
    }

    #[test]
    fn fixed_precision_pads_and_truncates() {
        assert_eq!(
            at(0).to_rfc3339_with_precision(6),
            "2025-11-21T11:46:41.000000Z"
        );
        assert_eq!(
            at(123_456_789).to_rfc3339_with_precision(3),
            "2025-11-21T11:46:41.123Z"
        );
    }

    #[test]
    fn truncation_rounds_down_from_the_epoch() {
        let t = at(123_456_789);
        assert_eq!(t.trunc_subsecs(6), at(123_456_000));
        assert_eq!(t.trunc_subsecs(0), at(0));
        let minute = t.truncate_to(SignedDuration::from_mins(1));
        assert_eq!(minute.to_string(), "2025-11-21T11:46:00Z");
        let before_epoch = Timestamp::new(-1, 500_000_000).unwrap();
        assert_eq!(
            before_epoch.trunc_subsecs(0),
            Timestamp::new(-1, 0).unwrap()
        );
    }

    #[test]
    fn saturating_moves_clamp_at_the_ends() {
        assert_eq!(
            Timestamp::MAX.saturating_add(SignedDuration::from_hours(1)),
            Timestamp::MAX
        );
        assert_eq!(
            Timestamp::MIN.saturating_sub(SignedDuration::from_hours(1)),
            Timestamp::MIN
        );
    }
}
