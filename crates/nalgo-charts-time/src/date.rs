use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A calendar date from year 0 to 9999, printed as `YYYY-MM-DD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(i32);

// Days from 1970-01-01 to the first and the last date
const FIRST: i32 = -719_528;
const LAST: i32 = 2_932_896;
// 1970-01-01 was a Thursday, the fourth day of an ISO week
const EPOCH_WEEKDAY: i32 = 3;

impl Date {
    /// 0000-01-01.
    pub const MIN: Self = Self(FIRST);
    /// 9999-12-31.
    pub const MAX: Self = Self(LAST);

    /// A date from its parts, or `None` when there is no such date.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(0..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 {
            return None;
        }
        let date = Self(days_from_civil(year, month, day));
        (date.day() == day).then_some(date)
    }

    /// The date `days` after 1970-01-01, held between the first and the last date.
    pub fn from_epoch_days(days: i64) -> Self {
        Self(days.clamp(i64::from(FIRST), i64::from(LAST)) as i32)
    }

    /// Days from 1970-01-01 to this date.
    pub const fn epoch_days(self) -> i32 {
        self.0
    }

    /// Year, month from 1 and day from 1.
    pub const fn parts(self) -> (i32, u8, u8) {
        civil_from_days(self.0)
    }

    /// The year.
    pub const fn year(self) -> i32 {
        self.parts().0
    }

    /// The month, January as 1.
    pub const fn month(self) -> u8 {
        self.parts().1
    }

    /// The day of the month, from 1.
    pub const fn day(self) -> u8 {
        self.parts().2
    }

    /// The day of the week, Monday as 1 and Sunday as 7.
    pub const fn weekday(self) -> u8 {
        (self.0 + EPOCH_WEEKDAY).rem_euclid(7) as u8 + 1
    }

    /// The Monday on or before this date, which names its ISO week.
    pub const fn week(self) -> i32 {
        self.0 - (self.0 + EPOCH_WEEKDAY).rem_euclid(7)
    }

    /// The date `days` later, or `None` past the last date and before the first.
    pub fn plus_days(self, days: i32) -> Option<Self> {
        let moved = self.0.checked_add(days)?;
        (FIRST..=LAST).contains(&moved).then_some(Self(moved))
    }
}

// Day counts by H. Hinnant, "chrono-Compatible Low-Level Date Algorithms": years start in March,
// so a leap day is the last day of its year, and 400 years hold 146,097 days
const fn days_from_civil(year: i32, month: u8, day: u8) -> i32 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let month_from_march = (month as i32 + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day as i32 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

const fn civil_from_days(days: i32) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + (month <= 2) as i32;
    (year, month as u8, day as u8)
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.parts();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

impl FromStr for Date {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |range: std::ops::Range<usize>| {
            let part = text.get(range)?;
            let digits = part.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| part.parse::<u16>().ok()).flatten()
        };
        let dashes = text.len() == 10 && text.get(4..5) == Some("-") && text.get(7..8) == Some("-");
        dashes
            .then(|| {
                Self::new(
                    i32::from(number(0..4)?),
                    u8::try_from(number(5..7)?).ok()?,
                    u8::try_from(number(8..10)?).ok()?,
                )
            })
            .flatten()
            .ok_or("not a date written as YYYY-MM-DD")
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = std::borrow::Cow::<'de, str>::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_follows_the_one_before_it() {
        let (mut year, mut month, mut day) = (0, 1_u8, 1_u8);
        for days in FIRST..=LAST {
            let date = Date(days);
            assert_eq!(date.parts(), (year, month, day));
            assert_eq!(Date::new(year, month, day), Some(date));
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let length = match month {
                2 => 28 + u8::from(leap),
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            day += 1;
            if day > length {
                day = 1;
                month += 1;
            }
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
        assert_eq!((year, month, day), (10_000, 1, 1));
    }

    #[test]
    fn weeks_start_on_monday() {
        let friday = Date::new(2026, 10, 16).unwrap();
        assert_eq!(friday.weekday(), 5);
        let monday = Date::new(2026, 10, 12).unwrap();
        assert_eq!((monday.weekday(), monday.week()), (1, monday.epoch_days()));
        assert_eq!(friday.week(), monday.week());
        let sunday = monday.plus_days(-1).unwrap();
        assert_eq!(sunday.weekday(), 7);
        assert_ne!(sunday.week(), monday.week());
        // The last days of a year can share a week with the first of the next
        let (dec, jan) = (Date::new(2026, 12, 31), Date::new(2027, 1, 1));
        assert_eq!(dec.unwrap().week(), jan.unwrap().week());
    }

    #[test]
    fn dates_read_and_print_as_iso_text() {
        let date = Date::new(2024, 2, 29).unwrap();
        assert_eq!(date.to_string(), "2024-02-29");
        assert_eq!("2024-02-29".parse(), Ok(date));
        assert_eq!(serde_json::to_string(&date).unwrap(), "\"2024-02-29\"");
        assert_eq!(
            serde_json::from_str::<Date>("\"2024-02-29\"").unwrap(),
            date
        );
        for bad in [
            "2025-02-29",
            "2024-13-01",
            "2024-00-10",
            "24-02-29",
            "2024/02/29",
            "+024-02-29",
        ] {
            assert!(bad.parse::<Date>().is_err(), "{bad}");
        }
    }

    #[test]
    fn days_stop_at_both_ends() {
        assert_eq!(Date::MAX.to_string(), "9999-12-31");
        assert_eq!(Date::MIN.to_string(), "0000-01-01");
        assert_eq!(Date::MAX.plus_days(1), None);
        assert_eq!(Date::MIN.plus_days(-1), None);
        assert_eq!(Date::from_epoch_days(i64::MAX), Date::MAX);
    }
}
