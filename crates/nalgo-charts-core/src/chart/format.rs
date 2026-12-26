//! Time labels, on the clock the host sets.

use nalgo_charts_time::{Local, Zone};

use super::Chart;
use crate::bars::DAY_MS;
use crate::locale::{Word, words};
use crate::number;
use crate::paint::text_width;
use crate::step::Step;

// 2000-01-01 22:00 UTC, where a 12 hour clock has two digits as well
const SAMPLE_MS: i64 = 946_764_000_000;

/// A day within a month on the axis, which is the same in every language.
const DAY: Word = Word {
    key: "",
    english: "{day}",
};

// The last `least` digits, zeros in front
fn push_digits(out: &mut String, n: i64, least: u32) {
    for place in (0..least).rev() {
        let digit = n / 10_i64.pow(place) % 10;
        out.push(char::from(b'0' + digit as u8));
    }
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
    /// at a new month on daily bars. True with it for a date among clock times or a new year.
    pub(super) fn axis_time(&self, ms: i64, previous: Option<i64>) -> (String, bool) {
        let t = self.on_clock(ms);
        let (year, m, _) = t.date.parts();
        let prev = previous.map(|p| self.on_clock(p).date);
        if self.bars.step().is_years() {
            return (year.to_string(), false);
        }
        if self.long_bars() {
            return match prev.map(|p| (p.year() == year, p.month() == m)) {
                Some((true, true)) => (self.dated(DAY, ms, t), false),
                Some((true, false)) => (self.month(t).to_owned(), false),
                _ => (self.dated(words::MONTH_YEAR, ms, t), true),
            };
        }
        if prev == Some(t.date) {
            return (self.dated(self.clock_word(), ms, t), false);
        }
        (self.dated(words::DAY_MONTH, ms, t), true)
    }

    /// The crosshair's time label: date and clock for intraday bars, the date alone otherwise.
    pub(super) fn crosshair_time(&self, ms: i64) -> String {
        let t = self.on_clock(ms);
        let word = if self.long_bars() {
            words::DATE
        } else {
            words::DATE_TIME
        };
        self.dated(word, ms, t)
    }

    fn month(&self, t: Local) -> &str {
        let word = words::MONTHS.get(usize::from(t.date.month()).wrapping_sub(1));
        word.map_or("", |w| self.locale.words.text(*w))
    }

    // The clock down to what tells two bars apart: minutes, seconds or milliseconds
    fn clock_word(&self) -> Word {
        match self.finest_ms() {
            1 => words::CLOCK_MS,
            1_000 => words::CLOCK_SECONDS,
            _ => words::CLOCK,
        }
    }

    // A time written as `word` says
    fn dated(&self, word: Word, ms: i64, t: Local) -> String {
        let mut out = String::with_capacity(32);
        self.push_dated(&mut out, word, ms, t);
        out
    }

    fn push_dated(&self, out: &mut String, word: Word, ms: i64, t: Local) {
        let own = &self.locale.words;
        own.push_filled(out, word, &mut |out, name| {
            let (n, least) = match name {
                "day" => (i64::from(t.date.day()), 2),
                "hour" => (t.hour().into(), 2),
                "minute" => (t.minute().into(), 2),
                "second" => ((t.seconds % 60).into(), 2),
                "ms" => (ms.rem_euclid(1_000), 3),
                "hour12" => {
                    let hour = i64::from((t.hour() + 11) % 12 + 1);
                    (hour, 1 + u32::from(hour > 9))
                }
                "year" => {
                    number::push_price(out, t.date.year().into(), 0);
                    return true;
                }
                "month" => {
                    out.push_str(self.month(t));
                    return true;
                }
                "weekday" => {
                    let day = words::WEEKDAYS.get(usize::from(t.date.weekday()).wrapping_sub(1));
                    out.push_str(day.map_or("", |d| own.text(*d)));
                    return true;
                }
                "half" => {
                    let half = if t.hour() < 12 { words::AM } else { words::PM };
                    out.push_str(own.text(half));
                    return true;
                }
                // Only the date asks for a clock, so this goes one deep
                "time" if word == words::DATE_TIME => {
                    self.push_dated(out, self.clock_word(), ms, t);
                    return true;
                }
                _ => return false,
            };
            push_digits(out, n, least);
            true
        });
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

    /// Width of the widest label on the time axis, in pixels.
    pub(super) fn time_label_width(&self) -> f64 {
        let word = match self.finest_ms() {
            60_000 => words::MONTH_YEAR,
            _ => self.clock_word(),
        };
        let sample = self.dated(word, SAMPLE_MS, Zone::UTC.local(SAMPLE_MS));
        text_width(&sample, self.text_px())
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
