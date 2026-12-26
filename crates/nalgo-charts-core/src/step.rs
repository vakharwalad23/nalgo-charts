//! How far one bar opens from the next: a fixed length under a day, and whole days or months of
//! the exchange's calendar from there on, since neither has a fixed length.

use nalgo_charts_time::{Date, Local, Zone};

/// The step from a bar's open to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Milliseconds.
    Fixed(i64),
    /// Calendar days at the exchange, with the bar's length in ms.
    Days(i32, Zone, i64),
    /// Calendar months at the exchange, with their usual length in ms.
    Months(i32, Zone, i64),
}

impl Step {
    /// The step of a timeframe such as `5m`, `3d`, `1w` or `1mo` whose bars last `period_ms`.
    pub fn of(timeframe: &str, period_ms: i64, zone: &Zone) -> Self {
        let digits = timeframe.bytes().take_while(u8::is_ascii_digit).count();
        let (n, unit) = timeframe.split_at(digits);
        let n = n.parse().unwrap_or(1).clamp(1, 1_000);
        match unit {
            "d" => Self::Days(n, zone.clone(), period_ms),
            "w" => Self::Days(7 * n, zone.clone(), period_ms),
            "mo" => Self::Months(n, zone.clone(), period_ms),
            _ => Self::Fixed(period_ms),
        }
    }

    /// The open `count` bars after the bar that opens at `from`, or before it when negative.
    pub fn after(&self, from: i64, count: i64) -> i64 {
        let (Self::Fixed(period) | Self::Days(_, _, period) | Self::Months(_, _, period)) = self;
        let moved = match self {
            Self::Fixed(_) => None,
            Self::Days(n, zone, _) => {
                let days = count.saturating_mul(i64::from(*n));
                on(zone, from, |t| t.date.plus_days(i32::try_from(days).ok()?))
            }
            Self::Months(n, zone, _) => {
                let months = count.saturating_mul(i64::from(*n));
                on(zone, from, |t| {
                    plus_months(t.date, i32::try_from(months).ok()?)
                })
            }
        };
        moved.unwrap_or_else(|| from.saturating_add(count.saturating_mul(*period)))
    }

    /// Bars from the open `from` to `time`, in part when it lies between two opens.
    pub fn count(&self, from: i64, time: i64) -> f64 {
        let (Self::Fixed(period) | Self::Days(_, _, period) | Self::Months(_, _, period)) = self;
        let near = (time - from) as f64 / *period as f64;
        if matches!(self, Self::Fixed(_)) {
            return near;
        }
        // Months differ from their usual length by days, so the count is off by little
        let mut k = near.floor() as i64;
        while self.after(from, k) > time {
            k -= 1;
        }
        while self.after(from, k + 1) <= time {
            k += 1;
        }
        let (a, b) = (self.after(from, k), self.after(from, k + 1));
        k as f64 + (time - a) as f64 / (b - a).max(1) as f64
    }
}

// The same time of day on the date `to` finds
fn on(zone: &Zone, ms: i64, to: impl FnOnce(Local) -> Option<Date>) -> Option<i64> {
    let local = zone.local(ms);
    // A bar's open is kept to the millisecond
    let rest = ms.rem_euclid(1_000);
    Some(zone.moment(to(local)?, i64::from(local.seconds)).ms() + rest)
}

// The same day of the month, or the month's last when it is shorter
fn plus_months(date: Date, months: i32) -> Option<Date> {
    let (year, month, day) = date.parts();
    let count = year
        .checked_mul(12)?
        .checked_add(i32::from(month) - 1)?
        .checked_add(months)?;
    let (year, month) = (count.div_euclid(12), count.rem_euclid(12) as u8 + 1);
    (28..=day.max(28))
        .rev()
        .map(|d| d.min(day))
        .find_map(|d| Date::new(year, month, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bars::DAY_MS;

    // New York around its clock change of 2026-11-01 06:00 UTC
    fn new_york() -> Zone {
        Zone::new(-14_400, vec![(1_793_512_800_000, -18_000)]).unwrap()
    }

    fn at(zone: &Zone, year: i32, month: u8, day: u8) -> i64 {
        zone.moment(Date::new(year, month, day).unwrap(), 0).ms()
    }

    #[test]
    fn months_open_on_the_same_day_of_the_exchanges_month() {
        // Midnight of 1 October in Kolkata is still September in UTC
        let zone = Zone::new(19_800, Vec::new()).unwrap();
        let step = Step::of("1mo", 30 * DAY_MS, &zone);
        let october = at(&zone, 2026, 10, 1);
        assert_eq!(step.after(october, 1), at(&zone, 2026, 11, 1));
        assert_eq!(step.after(october, 5), at(&zone, 2027, 3, 1));
        assert_eq!(step.after(october, -10), at(&zone, 2025, 12, 1));
        let quarter = Step::of("3mo", 91 * DAY_MS, &zone);
        assert_eq!(quarter.after(october, 1), at(&zone, 2027, 1, 1));
        // A bar stamped on a month's last day keeps to the last day
        let last = at(&zone, 2026, 10, 31);
        assert_eq!(step.after(last, 1), at(&zone, 2026, 11, 30));
        assert_eq!(step.after(last, 4), at(&zone, 2027, 2, 28));
    }

    #[test]
    fn days_and_weeks_keep_to_the_clock_when_it_changes() {
        let zone = new_york();
        let saturday = at(&zone, 2026, 10, 31);
        let day = Step::of("1d", DAY_MS, &zone);
        assert_eq!(day.after(saturday, 1) - saturday, DAY_MS);
        assert_eq!(day.after(saturday, 2) - saturday, 2 * DAY_MS + DAY_MS / 24);
        let week = Step::of("1w", 7 * DAY_MS, &zone);
        assert_eq!(week.after(saturday, 1), at(&zone, 2026, 11, 7));
        assert_eq!(Step::of("4h", DAY_MS / 6, &zone).after(0, 3), DAY_MS / 2);
    }

    #[test]
    fn counting_bars_undoes_stepping() {
        let zone = new_york();
        let from = at(&zone, 2026, 9, 1);
        for step in ["1d", "3d", "1w", "1mo", "3mo", "12mo"] {
            let period = match step {
                "1d" => 1,
                "3d" => 3,
                "1w" => 7,
                "1mo" => 30,
                "3mo" => 90,
                _ => 365,
            };
            let step = Step::of(step, period * DAY_MS, &zone);
            for k in -40..40 {
                let (a, b) = (step.after(from, k), step.after(from, k + 1));
                assert!(
                    (step.count(from, a) - k as f64).abs() < 1e-9,
                    "{step:?} {k}"
                );
                let half = step.count(from, a + (b - a) / 2);
                assert!((half - k as f64 - 0.5).abs() < 1e-6, "{step:?} {k} {half}");
            }
        }
    }

    #[test]
    fn steps_past_the_calendar_still_give_a_time() {
        let step = Step::of("12mo", 365 * DAY_MS, &Zone::UTC);
        assert!(step.after(0, 1_000_000) > step.after(0, 7_000));
        assert!(step.after(0, i64::MAX) > 0);
    }
}
