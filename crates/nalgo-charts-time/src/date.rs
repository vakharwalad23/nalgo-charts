use std::fmt;
use std::ops::{Add, AddAssign, Deref, Sub, SubAssign};
use std::str::FromStr;

use jiff::civil;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Timestamp;

/// A calendar date with no time zone, printed as `YYYY-MM-DD`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Date(civil::Date);

/// The date `year`-`month`-`day`; panics on a date that does not exist, so it suits constants and
/// tests while input goes through [`Date::new`].
pub const fn date(year: i16, month: i8, day: i8) -> Date {
    Date(civil::date(year, month, day))
}

impl Date {
    /// The earliest date jiff represents.
    pub const MIN: Self = Self(civil::Date::MIN);
    /// The latest date jiff represents.
    pub const MAX: Self = Self(civil::Date::MAX);

    /// The date `year`-`month`-`day`, or an error when it does not exist.
    pub fn new(year: i16, month: i8, day: i8) -> Result<Self, jiff::Error> {
        civil::Date::new(year, month, day).map(Self)
    }

    /// Parses `text` with a `strftime` style `format`.
    pub fn strptime(format: impl AsRef<[u8]>, text: impl AsRef<[u8]>) -> Result<Self, jiff::Error> {
        civil::Date::strptime(format, text).map(Self)
    }

    /// This date at `hour`:`minute`:`second`, or `None` when any part is out of range.
    pub fn checked_at(self, hour: u32, minute: u32, second: u32) -> Option<civil::DateTime> {
        let hour = i8::try_from(hour).ok()?;
        let minute = i8::try_from(minute).ok()?;
        let second = i8::try_from(second).ok()?;
        civil::Time::new(hour, minute, second, 0)
            .ok()
            .map(|t| self.0.to_datetime(t))
    }

    /// Every date from this one on, a day at a time.
    pub fn iter_days(self) -> impl Iterator<Item = Self> {
        self.0.series(Span::new().days(1)).map(Self)
    }

    /// ISO 8601 week-numbering year and week of this date.
    pub fn iso_week(self) -> (i16, i8) {
        let week = self.0.iso_week_date();
        (week.year(), week.week())
    }

    /// The jiff date underneath.
    pub fn to_jiff(self) -> civil::Date {
        self.0
    }

    /// The day after, or an error past the last date.
    pub fn tomorrow(self) -> Result<Self, jiff::Error> {
        self.0.tomorrow().map(Self)
    }

    /// The day before, or an error before the first date.
    pub fn yesterday(self) -> Result<Self, jiff::Error> {
        self.0.yesterday().map(Self)
    }

    /// This date moved by a duration (whole days) or a span, or an error past the range.
    pub fn checked_add<A: Into<civil::DateArithmetic>>(self, by: A) -> Result<Self, jiff::Error> {
        self.0.checked_add(by).map(Self)
    }

    /// This date moved back by a duration (whole days) or a span, or an error past the range.
    pub fn checked_sub<A: Into<civil::DateArithmetic>>(self, by: A) -> Result<Self, jiff::Error> {
        self.0.checked_sub(by).map(Self)
    }

    /// The first day of this date's month.
    pub fn first_of_month(self) -> Self {
        Self(self.0.first_of_month())
    }

    /// The last day of this date's month.
    pub fn last_of_month(self) -> Self {
        Self(self.0.last_of_month())
    }

    /// Whole days from `earlier` to this date (negative when `earlier` is later).
    pub fn days_since(self, earlier: Self) -> i64 {
        i64::from(self.0.since(earlier.0).map_or(0, |span| span.get_days()))
    }

    /// The instant this date's midnight falls on in `tz`.
    pub fn start_in(self, tz: &TimeZone) -> Result<Timestamp, jiff::Error> {
        Timestamp::from_local(self.0.to_datetime(civil::Time::midnight()), tz)
    }

    /// The instant this date's midnight falls on in UTC.
    pub fn start_utc(self) -> Result<Timestamp, jiff::Error> {
        self.start_in(&TimeZone::UTC)
    }
}

impl Deref for Date {
    type Target = civil::Date;

    fn deref(&self) -> &civil::Date {
        &self.0
    }
}

impl From<civil::Date> for Date {
    fn from(value: civil::Date) -> Self {
        Self(value)
    }
}

impl From<Date> for civil::Date {
    fn from(value: Date) -> Self {
        value.0
    }
}

impl Add<SignedDuration> for Date {
    type Output = Self;

    fn add(self, rhs: SignedDuration) -> Self {
        Self(self.0 + rhs)
    }
}

impl AddAssign<SignedDuration> for Date {
    fn add_assign(&mut self, rhs: SignedDuration) {
        self.0 += rhs;
    }
}

impl Sub<SignedDuration> for Date {
    type Output = Self;

    fn sub(self, rhs: SignedDuration) -> Self {
        Self(self.0 - rhs)
    }
}

impl SubAssign<SignedDuration> for Date {
    fn sub_assign(&mut self, rhs: SignedDuration) {
        self.0 -= rhs;
    }
}

impl Add<Span> for Date {
    type Output = Self;

    fn add(self, rhs: Span) -> Self {
        Self(self.0 + rhs)
    }
}

impl Sub<Span> for Date {
    type Output = Self;

    fn sub(self, rhs: Span) -> Self {
        Self(self.0 - rhs)
    }
}

impl Sub for Date {
    type Output = SignedDuration;

    fn sub(self, rhs: Self) -> SignedDuration {
        self.0.duration_since(rhs.0)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for Date {
    type Err = jiff::Error;

    fn from_str(s: &str) -> Result<Self, jiff::Error> {
        s.parse::<civil::Date>().map(Self)
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        civil::Date::deserialize(deserializer).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days;

    #[test]
    fn prints_and_parses_iso_dates() {
        let d = date(2026, 11, 21);
        assert_eq!(d.to_string(), "2026-11-21");
        assert_eq!(serde_json::to_string(&d).unwrap(), "\"2026-11-21\"");
        assert_eq!("2026-11-21".parse::<Date>().unwrap(), d);
    }

    #[test]
    fn whole_day_arithmetic() {
        let d = date(2026, 2, 27);
        assert_eq!(d + days(2), date(2026, 3, 1));
        assert_eq!(date(2026, 3, 1) - d, days(2));
        assert_eq!(date(2026, 3, 1).days_since(d), 2);
        assert_eq!(d.days_since(date(2026, 3, 1)), -2);
    }

    #[test]
    fn checked_times_and_day_series() {
        let d = date(2026, 11, 21);
        assert_eq!(d.checked_at(9, 15, 0), Some(d.at(9, 15, 0, 0)));
        assert_eq!(d.checked_at(24, 0, 0), None);
        let next: Vec<Date> = d.iter_days().take(3).collect();
        assert_eq!(next, vec![d, date(2026, 11, 22), date(2026, 11, 23)]);
    }
}
