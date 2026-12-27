//! Trading sessions the chart's bars fall in, from the table the page passes; a date the table
//! lacks takes the hours of the nearest date it has.

use crate::bars::SessionInfo;
use nalgo_charts_time::{Date, Time, TimeZone, Timestamp};

/// One trading session as the calendar reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionDay {
    /// Exchange date.
    pub date: Date,
    /// Open time.
    pub open: Timestamp,
    /// Close time.
    pub close: Timestamp,
}

/// The sessions of a chart's date range, sorted by date.
#[derive(Clone, Debug, Default)]
pub struct Sessions {
    days: Vec<SessionDay>,
    // Weekdays the table trades on, Monday first; none when the table is empty
    weekdays: [bool; 7],
}

/// India Standard Time, which has had no daylight saving since 1945.
pub(crate) fn ist() -> &'static TimeZone {
    nalgo_charts_time::ist()
}

/// The exchange date of a moment.
pub(crate) fn exchange_date(at: Timestamp) -> Date {
    at.date_in(ist())
}

/// Seconds after exchange midnight.
pub(crate) fn exchange_seconds(at: Timestamp) -> u32 {
    let local = at.datetime_in(ist()).time();
    u32::try_from(local.duration_since(Time::midnight()).as_secs()).unwrap_or(0)
}

fn at(date: Date, time: Time) -> Timestamp {
    let local = date.to_datetime(time);
    Timestamp::from_local(local, ist())
        .or_else(|_| Timestamp::from_utc_datetime(local))
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

fn whole_day(date: Date) -> SessionDay {
    let open = at(date, Time::midnight());
    SessionDay {
        date,
        open,
        close: open.saturating_add(nalgo_charts_time::days(1)),
    }
}

impl SessionDay {
    /// A session from its open and close; the date is the exchange date of the open.
    pub fn from_times(open: Timestamp, close: Timestamp) -> Self {
        Self {
            date: exchange_date(open),
            open,
            close,
        }
    }
}

impl Sessions {
    /// A table from the calendar; later entries for a date replace earlier ones.
    pub fn new(mut days: Vec<SessionDay>) -> Self {
        days.sort_by_key(|d| d.date);
        days.dedup_by(|later, earlier| {
            let same = later.date == earlier.date;
            if same {
                *earlier = *later;
            }
            same
        });
        let mut weekdays = [false; 7];
        for day in &days {
            if let Some(slot) =
                weekdays.get_mut(day.date.weekday().to_monday_zero_offset() as usize)
            {
                *slot = true;
            }
        }
        Self { days, weekdays }
    }

    // A table without dates says nothing about weekends, so every day may trade
    fn trades_on(&self, date: Date) -> bool {
        let day = date.weekday().to_monday_zero_offset() as usize;
        !self.weekdays.contains(&true) || self.weekdays.get(day).copied().unwrap_or(false)
    }

    fn find(&self, date: Date) -> Result<usize, usize> {
        self.days.binary_search_by_key(&date, |d| d.date)
    }

    /// The session of a date: the table's, else the nearest table date's hours on that date
    /// (the earlier one on a tie), else the whole exchange day.
    pub fn day(&self, date: Date) -> SessionDay {
        let i = match self.find(date) {
            Ok(i) => return self.days.get(i).copied().unwrap_or_else(|| whole_day(date)),
            Err(i) => i,
        };
        let before = i.checked_sub(1).and_then(|p| self.days.get(p));
        let nearest = match (before, self.days.get(i)) {
            (Some(b), Some(a)) if a.date - date < date - b.date => Some(a),
            (Some(b), _) => Some(b),
            (None, after) => after,
        };
        match nearest {
            Some(near) => {
                let time = |t: Timestamp| t.in_tz(ist()).time();
                let open = at(date, time(near.open));
                // A session past midnight keeps its length
                let close = open.saturating_add(near.close - near.open);
                SessionDay { date, open, close }
            }
            None => whole_day(date),
        }
    }

    // The table's next date when the date lies within the table, else the next weekday
    fn next_date(&self, date: Date) -> Date {
        let within = self.days.first().is_some_and(|f| f.date <= date);
        let i = match self.find(date) {
            Ok(i) => i + 1,
            Err(i) => i,
        };
        if let Some(d) = self.days.get(i).filter(|_| within) {
            return d.date;
        }
        let mut d = date;
        while let Ok(next) = d.tomorrow() {
            d = next;
            if self.trades_on(d) {
                break;
            }
        }
        d
    }

    /// The trading date before this one: the table's, or the trading weekday before.
    pub(crate) fn previous_date(&self, date: Date) -> Date {
        let i = match self.find(date) {
            Ok(i) | Err(i) => i,
        };
        if let Some(d) = i.checked_sub(1).and_then(|p| self.days.get(p)) {
            return d.date;
        }
        let mut d = date;
        while let Ok(previous) = d.yesterday() {
            d = previous;
            if self.trades_on(d) {
                break;
            }
        }
        d
    }

    /// The session facts the bar aggregator needs.
    pub fn info(&self, date: Date) -> SessionInfo {
        let day = self.day(date);
        let next = self.next_date(date);
        SessionInfo {
            date,
            open: day.open,
            close: day.close,
            last_of_week: next.iso_week() != date.iso_week(),
            last_of_month: next.month() != date.month() || next.year() != date.year(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(m: i8, day: i8) -> Date {
        Date::new(2026, m, day).ok().unwrap()
    }

    fn hm(h: i8, m: i8) -> Time {
        Time::new(h, m, 0, 0).ok().unwrap()
    }

    #[test]
    fn dates_at_the_ends_of_the_calendar_stop_there_instead_of_panicking() {
        let empty = Sessions::new(Vec::new());
        assert_eq!(empty.next_date(Date::MAX), Date::MAX);
        assert_eq!(empty.previous_date(Date::MIN), Date::MIN);
        let last = empty.day(Date::MAX);
        assert!(last.close >= last.open);
    }

    fn session(date: Date, open: (i8, i8), close: (i8, i8)) -> SessionDay {
        SessionDay {
            date,
            open: at(date, hm(open.0, open.1)),
            close: at(date, hm(close.0, close.1)),
        }
    }

    #[test]
    fn dates_outside_the_table_take_the_nearest_dates_hours() {
        // Thursday and Friday of one week, then Monday of the next
        let s = Sessions::new(vec![
            session(d(10, 8), (9, 15), (15, 30)),
            session(d(10, 9), (9, 15), (15, 40)),
            session(d(10, 12), (9, 0), (23, 30)),
        ]);
        let info = s.info(d(10, 16));
        assert_eq!(exchange_seconds(info.open), 9 * 3600);
        assert_eq!(exchange_seconds(info.close), 23 * 3600 + 30 * 60);
        let before = s.day(d(10, 1));
        assert_eq!(exchange_seconds(before.close), 15 * 3600 + 30 * 60);
        // Weekends follow the table: no Saturday or Sunday in it
        assert!(s.info(d(10, 16)).last_of_week);
        assert!(!s.info(d(10, 15)).last_of_week);
        assert!(s.info(d(10, 30)).last_of_month);
        assert_eq!(s.previous_date(d(10, 5)), d(10, 2));
        // A table that trades Saturdays keeps them
        let six = Sessions::new(vec![session(d(10, 10), (9, 15), (15, 30))]);
        assert!(!six.info(d(10, 16)).last_of_week);
        assert!(six.info(d(10, 17)).last_of_week);
    }

    #[test]
    fn an_empty_table_trades_the_whole_day_every_day() {
        let s = Sessions::default();
        let day = s.day(d(10, 10));
        assert_eq!(exchange_seconds(day.open), 0);
        assert_eq!(day.close - day.open, nalgo_charts_time::days(1));
        assert_eq!(s.previous_date(d(10, 12)), d(10, 11));
        assert!(s.info(d(10, 11)).last_of_week);
    }

    #[test]
    fn the_table_sets_hours_and_week_ends() {
        let special = session(d(11, 8), (18, 0), (19, 0));
        let thu = session(d(11, 5), (9, 15), (15, 30));
        let s = Sessions::new(vec![special, thu]);
        assert_eq!(s.day(d(11, 8)).open, special.open);
        assert!(!s.info(d(11, 5)).last_of_week);
        assert!(s.info(d(11, 8)).last_of_week);
        assert_eq!(s.previous_date(d(11, 8)), d(11, 5));
        assert_eq!(s.previous_date(d(11, 5)), d(11, 1));
        assert_eq!(exchange_date(special.open), d(11, 8));
    }
}
