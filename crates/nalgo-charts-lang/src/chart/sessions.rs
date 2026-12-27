//! Trading sessions the chart's bars fall in, from the table the host passes; a date the table
//! lacks takes the hours of the nearest date it has.

use nalgo_charts_time::{Date, Timestamp, Zone};

use crate::bars::SessionInfo;

/// Days in a week.
const WEEK: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SessionDay {
    date: Date,
    open: Timestamp,
    close: Timestamp,
}

/// The sessions of a chart's date range in the exchange's time zone.
#[derive(Clone, Debug, Default)]
pub struct Sessions {
    zone: Zone,
    // Sorted by date, one a date
    days: Vec<SessionDay>,
    // Weekdays the table trades on, Monday first; none when the table is empty
    weekdays: [bool; WEEK],
}

impl Sessions {
    /// A table from pairs of an open and a close in ms since the epoch. A session belongs to the
    /// date most of it lies on, so one from Sunday evening to Monday afternoon is Monday's. Parts
    /// of one date, around a lunch break, join. A pair that does not close after its open is left
    /// out. Without a pair, every date trades from midnight to midnight.
    pub fn new(zone: Zone, times: &[(i64, i64)]) -> Self {
        let mut days: Vec<SessionDay> = times
            .iter()
            .filter(|(open, close)| close > open)
            .filter_map(|(open, close)| {
                let (open, close) = (Timestamp::from_ms(*open)?, Timestamp::from_ms(*close)?);
                let middle = open.ms() + (close.ms() - open.ms()) / 2;
                Some(SessionDay {
                    date: zone.local(middle).date,
                    open,
                    close,
                })
            })
            .collect();
        days.sort_by_key(|d| d.date);
        days.dedup_by(|part, kept| {
            let same = part.date == kept.date;
            if same {
                kept.open = kept.open.min(part.open);
                kept.close = kept.close.max(part.close);
            }
            same
        });
        let mut weekdays = [false; WEEK];
        for day in &days {
            if let Some(slot) = weekdays.get_mut(usize::from(day.date.weekday() - 1)) {
                *slot = true;
            }
        }
        Self {
            zone,
            days,
            weekdays,
        }
    }

    /// Seconds since midnight on the exchange's clock.
    pub(crate) fn clock(&self, at: Timestamp) -> u32 {
        self.zone.local(at.ms()).seconds
    }

    // A table without dates says nothing about weekends, so every day may trade
    fn trades_on(&self, date: Date) -> bool {
        let day = usize::from(date.weekday() - 1);
        self.days.is_empty() || self.weekdays.get(day).copied().unwrap_or(false)
    }

    fn find(&self, date: Date) -> Result<usize, usize> {
        self.days.binary_search_by_key(&date, |d| d.date)
    }

    fn whole_day(&self, date: Date) -> SessionDay {
        let open = self.zone.moment(date, 0);
        // The next midnight, which is 23 or 25 hours away where the clock changes
        let close = match date.plus_days(1) {
            Some(next) => self.zone.moment(next, 0),
            None => open.plus_ms(nalgo_charts_time::DAY_MS),
        };
        SessionDay { date, open, close }
    }

    // The session of a date: the table's, else the nearest table date's hours on that date (the
    // earlier one on a tie), else the whole day
    fn day(&self, date: Date) -> SessionDay {
        let i = match self.find(date) {
            Ok(i) => {
                return self
                    .days
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| self.whole_day(date));
            }
            Err(i) => i,
        };
        let away = |d: &SessionDay| d.date.epoch_days().abs_diff(date.epoch_days());
        let before = i.checked_sub(1).and_then(|p| self.days.get(p));
        let near = match (before, self.days.get(i)) {
            (Some(b), Some(a)) => Some(if away(a) < away(b) { a } else { b }),
            (b, a) => b.or(a),
        };
        let Some(near) = near else {
            return self.whole_day(date);
        };
        // The same reading of the clock, which can be the evening before
        let same = |t: Timestamp| {
            let local = self.zone.local(t.ms());
            let days = local.date.epoch_days() - near.date.epoch_days();
            let on = date.plus_days(days).unwrap_or(date);
            self.zone.moment(on, i64::from(local.seconds))
        };
        let (open, close) = (same(near.open), same(near.close));
        SessionDay {
            date,
            open,
            close: close.max(open),
        }
    }

    // The table's next date when the date lies within the table, else the next trading weekday
    fn next_date(&self, date: Date) -> Date {
        let within = self.days.first().is_some_and(|f| f.date <= date);
        let i = match self.find(date) {
            Ok(i) => i + 1,
            Err(i) => i,
        };
        match self.days.get(i).filter(|_| within) {
            Some(d) => d.date,
            None => self.weekday_from(date, 1),
        }
    }

    /// The trading date before this one: the table's, or the trading weekday before.
    pub(crate) fn previous_date(&self, date: Date) -> Date {
        let (Ok(i) | Err(i)) = self.find(date);
        match i.checked_sub(1).and_then(|p| self.days.get(p)) {
            Some(d) => d.date,
            None => self.weekday_from(date, -1),
        }
    }

    // The nearest date a step at a time that may trade; the date itself at the calendar's end
    fn weekday_from(&self, date: Date, step: i32) -> Date {
        (1..=WEEK as i32)
            .map_while(|n| date.plus_days(n * step))
            .find(|d| self.trades_on(*d))
            .unwrap_or(date)
    }

    /// The session facts of a trading date.
    pub fn info(&self, date: Date) -> SessionInfo {
        let day = self.day(date);
        SessionInfo {
            date,
            open: day.open,
            close: day.close,
            next: self.next_date(date),
        }
    }

    /// The session a moment falls in; outside every session, that of its date on the clock.
    pub fn at(&self, moment: Timestamp) -> SessionInfo {
        let holds = |d: &SessionDay| d.open <= moment && moment < d.close;
        let i = self.days.partition_point(|d| d.open <= moment);
        if let Some(day) = i.checked_sub(1).and_then(|p| self.days.get(p))
            && holds(day)
        {
            return self.info(day.date);
        }
        let date = self.zone.local(moment.ms()).date;
        let held = [0, 1, -1]
            .into_iter()
            .filter_map(|n| date.plus_days(n))
            .find(|d| holds(&self.day(*d)));
        self.info(held.unwrap_or(date))
    }
}

#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
