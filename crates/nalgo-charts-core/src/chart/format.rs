//! Time labels, on the clock the host sets.

use nalgo_charts_time::Local;

use super::Chart;
use crate::bars::DAY_MS;
pub use crate::number::price;
use crate::step::Step;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn month(t: Local) -> &'static str {
    let index = usize::from(t.date.month() - 1);
    MONTHS.get(index).copied().unwrap_or_default()
}

fn weekday(t: Local) -> &'static str {
    let index = usize::from(t.date.weekday() - 1);
    WEEKDAYS.get(index).copied().unwrap_or_default()
}

impl Chart {
    fn long_bars(&self) -> bool {
        self.bars.step().is_dates() || self.bars.period_ms() % DAY_MS == 0
    }

    // A long bar is dated by its exchange, wherever the reader is
    fn on_clock(&self, ms: i64) -> Local {
        if self.long_bars() {
            Local {
                date: self.calendar.date_of(ms),
                ..self.calendar.zone.local(ms)
            }
        } else {
            self.zone.local(ms)
        }
    }

    /// An axis label for a bar: the clock within a day, the date at a new day, the month and year
    /// at a new month on daily bars.
    pub(super) fn axis_time(&self, ms: i64, previous: Option<i64>) -> String {
        let t = self.on_clock(ms);
        let (year, m, day) = t.date.parts();
        let prev = previous.map(|p| self.on_clock(p).date);
        if self.bars.step().is_years() {
            return year.to_string();
        }
        if self.long_bars() {
            return match prev.map(|p| (p.year() == year, p.month() == m)) {
                Some((true, true)) => format!("{day:02}"),
                Some((true, false)) => month(t).to_owned(),
                _ => format!("{} {year}", month(t)),
            };
        }
        if prev == Some(t.date) {
            return self.clock(ms, t);
        }
        format!("{day:02} {}", month(t))
    }

    /// The crosshair's time label: date and clock for intraday bars, the date alone otherwise.
    pub(super) fn crosshair_time(&self, ms: i64) -> String {
        let t = self.on_clock(ms);
        let day = format!("{} {:02} {}", weekday(t), t.date.day(), month(t));
        if self.long_bars() {
            format!("{day} {}", t.date.year())
        } else {
            format!("{day} {}", self.clock(ms, t))
        }
    }

    // The clock down to what tells two bars apart: minutes, seconds or milliseconds
    fn clock(&self, ms: i64, t: Local) -> String {
        let (h, m, s) = (t.hour(), t.minute(), t.seconds % 60);
        match self.finest_ms() {
            1 => format!("{h:02}:{m:02}:{s:02}.{:03}", ms.rem_euclid(1_000)),
            1_000 => format!("{h:02}:{m:02}:{s:02}"),
            _ => format!("{h:02}:{m:02}"),
        }
    }

    fn finest_ms(&self) -> i64 {
        let period = self.bars.period_ms();
        if matches!(self.bars.step(), Step::Trades(..)) || period % 1_000 != 0 {
            1
        } else if period % 60_000 != 0 {
            1_000
        } else {
            60_000
        }
    }

    /// Characters of the widest label on the time axis.
    pub(super) fn time_label_chars(&self) -> usize {
        match self.finest_ms() {
            1 => "00:00:00.000".len(),
            1_000 => "00:00:00".len(),
            _ => "Jan 2000".len(),
        }
    }

    /// Whether a session begins between two bars: one of the sessions set, or a new date at the
    /// exchange without any.
    pub(super) fn new_session(&self, before: i64, after: i64) -> bool {
        let calendar = &self.calendar;
        if calendar.sessions().is_empty() {
            return calendar.date_of(before) != calendar.date_of(after);
        }
        calendar.opened(before) != calendar.opened(after)
    }
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
