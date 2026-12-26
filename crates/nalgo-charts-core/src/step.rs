//! How one bar follows another: after a fixed time, after a number of trades, or on whole days,
//! weeks, months or years of the exchange's calendar, which have no fixed length.

use std::sync::Arc;

use nalgo_charts_time::{Date, Local};

use crate::calendar::Calendar;

/// The step from a bar to the next.
#[derive(Clone, Debug)]
pub(crate) enum Step {
    /// Milliseconds.
    Fixed(i64),
    /// Trades, with the time in ms one such bar is taken to last where no bar exists.
    Trades(u32, i64),
    /// Calendar days or longer.
    Dates(Dates),
}

/// Bars of whole calendar units.
#[derive(Clone, Debug)]
pub(crate) struct Dates {
    unit: Unit,
    n: i32,
    period_ms: i64,
    calendar: Arc<Calendar>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Days,
    Weeks,
    Months,
}

/// Where a moment falls, seen from a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Before it.
    Before,
    /// In it.
    Inside,
    /// In a later bar, which opens at this time.
    Later(i64),
}

impl Step {
    /// The step of a timeframe such as `100t`, `5m`, `3d`, `1w`, `1mo` or `1y` whose bars last
    /// about `period_ms`.
    pub fn of(timeframe: &str, period_ms: i64, calendar: &Arc<Calendar>) -> Self {
        if timeframe == "tick" {
            return Self::Trades(1, period_ms);
        }
        let digits = timeframe.bytes().take_while(u8::is_ascii_digit).count();
        let (n, unit) = timeframe.split_at(digits);
        let n = n.parse().unwrap_or(1).clamp(1, i32::MAX / 12);
        let (unit, n) = match unit {
            "t" => return Self::Trades(n.unsigned_abs(), period_ms),
            "d" => (Unit::Days, n),
            "w" => (Unit::Weeks, n),
            "mo" => (Unit::Months, n),
            "y" => (Unit::Months, 12 * n),
            _ => return Self::Fixed(period_ms),
        };
        Self::Dates(Dates {
            unit,
            n,
            period_ms,
            calendar: Arc::clone(calendar),
        })
    }

    /// The open `count` bars after the bar that opens at `from`, or before it when negative.
    pub fn after(&self, from: i64, count: i64) -> i64 {
        let period = match self {
            Self::Fixed(period) | Self::Trades(_, period) => *period,
            Self::Dates(dates) => match dates.after(from, count) {
                Some(at) => return at,
                None => dates.period_ms,
            },
        };
        from.saturating_add(count.saturating_mul(period))
    }

    /// Bars from the open `from` to `time`, in part when it lies between two opens.
    pub fn count(&self, from: i64, time: i64) -> f64 {
        let dates = match self {
            Self::Fixed(period) | Self::Trades(_, period) => {
                return (time - from) as f64 / *period as f64;
            }
            Self::Dates(dates) => dates,
        };
        // Months differ from their usual length by days, so the count is off by little
        let mut k = ((time - from) as f64 / dates.period_ms as f64).floor() as i64;
        while self.after(from, k) > time {
            k -= 1;
        }
        while self.after(from, k + 1) <= time {
            k += 1;
        }
        let (a, b) = (self.after(from, k), self.after(from, k + 1));
        k as f64 + (time - a) as f64 / (b - a).max(1) as f64
    }

    /// Where `at` falls from the bar that opens at `open`. Trades are counted, not timed, so a
    /// moment after such a bar only starts another.
    pub fn place(&self, open: i64, at: i64) -> Place {
        match self {
            Self::Fixed(_) | Self::Trades(..) if at < open => Place::Before,
            Self::Fixed(period) => match (at - open) / period {
                0 => Place::Inside,
                k => Place::Later(open + k * period),
            },
            Self::Trades(..) if at == open => Place::Inside,
            Self::Trades(..) => Place::Later(at),
            Self::Dates(dates) => dates.place(open, at),
        }
    }

    /// The open of the first bar of a chart, which holds `at`: whole steps from 1970, whole
    /// months and years from a January.
    pub fn first_open(&self, at: i64) -> i64 {
        match self {
            Self::Fixed(period) => at - at.rem_euclid(*period),
            Self::Trades(..) => at,
            Self::Dates(dates) => dates.first_open(at),
        }
    }

    /// When the bar that opens at `open` closes: at its last session's close when the sessions
    /// are known, else when the next one opens. `None` for a bar of trades.
    pub fn close_of(&self, open: i64, calendar: &Calendar) -> Option<i64> {
        match self {
            Self::Trades(..) => None,
            Self::Fixed(period) => {
                let end = open.saturating_add(*period);
                let session = calendar
                    .session_at(open)
                    .filter(|_| *period < nalgo_charts_time::DAY_MS);
                Some(session.map_or(end, |(_, close)| end.min(close)))
            }
            Self::Dates(dates) => dates.close_of(open),
        }
    }

    /// Whether bars follow the calendar.
    pub fn is_dates(&self) -> bool {
        matches!(self, Self::Dates(_))
    }

    /// Whether bars are whole years.
    pub fn is_years(&self) -> bool {
        matches!(self, Self::Dates(d) if d.unit == Unit::Months && d.n % 12 == 0)
    }
}

impl Dates {
    fn after(&self, from: i64, count: i64) -> Option<i64> {
        let by = i32::try_from(count.checked_mul(i64::from(self.n))?).ok()?;
        self.shifted(from, |date| match self.unit {
            Unit::Days => date.plus_days(by),
            Unit::Weeks => date.plus_days(by.checked_mul(7)?),
            Unit::Months => plus_months(date, by),
        })
    }

    // The same time of day on another date, kept to the millisecond
    fn shifted(&self, from: i64, to: impl FnOnce(Date) -> Option<Date>) -> Option<i64> {
        let zone = &self.calendar.zone;
        let Local { date, seconds } = zone.local(from);
        Some(zone.moment(to(date)?, i64::from(seconds)).ms() + from.rem_euclid(1_000))
    }

    // How many bars after the one that holds the date `last` the date `at` lies, and the first
    // date of that bar. A week starts on Monday, or on Sunday where the bars are stamped so;
    // months that fill a year and whole years start where the calendar's do, and other counts
    // run on from the bar before.
    fn bar_of(&self, last: Date, at: Date) -> (i32, Option<Date>) {
        match self.unit {
            Unit::Days => {
                let k = (at.epoch_days() - last.epoch_days()).div_euclid(self.n);
                (
                    k,
                    k.checked_mul(self.n).and_then(|days| last.plus_days(days)),
                )
            }
            Unit::Weeks => {
                let early = i32::from(last.weekday() == 7);
                let week = |d: Date| d.plus_days(early).unwrap_or(d).week();
                let k = (week(at) - week(last)).div_euclid(7 * self.n);
                let first = k
                    .checked_mul(7 * self.n)
                    .map(|days| week(last) + days - early);
                (k, first.map(|d| Date::from_epoch_days(i64::from(d))))
            }
            Unit::Months => {
                let month = |d: Date| d.year() * 12 + i32::from(d.month()) - 1;
                let origin = if 12 % self.n == 0 {
                    month(last).div_euclid(self.n) * self.n
                } else if self.n % 12 == 0 {
                    last.year() * 12
                } else {
                    month(last)
                };
                let k = (month(at) - origin).div_euclid(self.n);
                let first = k.checked_mul(self.n).and_then(|m| origin.checked_add(m));
                let first =
                    first.and_then(|m| Date::new(m.div_euclid(12), m.rem_euclid(12) as u8 + 1, 1));
                (k, first)
            }
        }
    }

    fn place(&self, open: i64, at: i64) -> Place {
        let last = self.calendar.date_of(open);
        let (k, first) = self.bar_of(last, self.calendar.date_of(at));
        match k {
            ..0 => Place::Before,
            0 => Place::Inside,
            _ => {
                // Stamped as the bars before it are: the same time of day, and the evening before
                // its first trading day where theirs is
                let next = self.shifted(open, |date| {
                    first?.plus_days(date.epoch_days() - last.epoch_days())
                });
                Place::Later(next.unwrap_or(at).max(open + 1))
            }
        }
    }

    fn first_open(&self, at: i64) -> i64 {
        let origin = match self.unit {
            Unit::Days => Some(Date::from_epoch_days(0)),
            // The Monday of the week of 1970-01-01
            Unit::Weeks => Some(Date::from_epoch_days(-3)),
            Unit::Months => Date::new(0, 1, 1),
        };
        let first = origin.and_then(|o| self.bar_of(o, self.calendar.date_of(at)).1);
        first.map_or(at, |date| self.calendar.zone.moment(date, 0).ms())
    }

    fn close_of(&self, open: i64) -> Option<i64> {
        let last = self.calendar.date_of(open);
        // A date in the next bar, wherever this one starts
        let ahead = match self.unit {
            Unit::Days => last.plus_days(self.n),
            Unit::Weeks => last.plus_days(self.n.checked_mul(7)?),
            Unit::Months => plus_months(last, self.n),
        }?;
        let next = self.bar_of(last, ahead).1?;
        let end = self.calendar.zone.moment(next, 0).ms();
        let sessions = self.calendar.sessions();
        // Sessions of the next bar can open the evening before it
        let of_next = |s: &(i64, i64)| self.calendar.date_of(s.0) >= next;
        let split = sessions.partition_point(|s| !of_next(s));
        let close = split
            .checked_sub(1)
            .and_then(|i| sessions.get(i))
            .map(|s| s.1);
        // A table that ends inside the bar does not tell its last session, but for a single day
        let told = split < sessions.len() || (self.unit == Unit::Days && self.n == 1);
        Some(close.filter(|c| told && *c > open).unwrap_or(end))
    }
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
        .find_map(|d| Date::new(year, month, d.min(day)))
}

#[cfg(test)]
#[path = "step_tests.rs"]
mod tests;
