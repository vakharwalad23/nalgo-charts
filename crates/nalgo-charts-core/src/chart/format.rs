//! Time labels, on the clock the host sets.

use nalgo_charts_time::Local;

use super::Chart;
use crate::bars::DAY_MS;
pub use crate::number::price;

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
        self.bars.period_ms() >= DAY_MS
    }

    // A long bar is dated by its exchange, wherever the reader is
    fn on_clock(&self, ms: i64) -> Local {
        if self.long_bars() {
            self.exchange.local(ms)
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
        if self.long_bars() {
            return match prev.map(|p| (p.year() == year, p.month() == m)) {
                Some((true, true)) => format!("{day:02}"),
                Some((true, false)) => month(t).to_owned(),
                _ => format!("{} {year}", month(t)),
            };
        }
        if prev == Some(t.date) {
            // Bars shorter than a minute need their seconds told apart
            if self.bars.period_ms() < 60_000 {
                return clock_seconds(t);
            }
            return clock(t);
        }
        format!("{day:02} {}", month(t))
    }

    /// The crosshair's time label: date and clock for intraday bars, the date alone otherwise.
    pub(super) fn crosshair_time(&self, ms: i64) -> String {
        let t = self.on_clock(ms);
        let day = format!("{} {:02} {}", weekday(t), t.date.day(), month(t));
        if self.long_bars() {
            format!("{day} {}", t.date.year())
        } else if self.bars.period_ms() < 60_000 {
            format!("{day} {}", clock_seconds(t))
        } else {
            format!("{day} {}", clock(t))
        }
    }

    /// Whether a session begins between two bars: one of the sessions set, or a new date at the
    /// exchange without any.
    pub(super) fn new_session(&self, before: i64, after: i64) -> bool {
        if self.sessions.is_empty() {
            return self.exchange.local(before).date != self.exchange.local(after).date;
        }
        let begun = |ms: i64| self.sessions.partition_point(|(open, _)| *open <= ms);
        begun(before) != begun(after)
    }
}

fn clock(t: Local) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

fn clock_seconds(t: Local) -> String {
    format!("{}:{:02}", clock(t), t.seconds % 60)
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
