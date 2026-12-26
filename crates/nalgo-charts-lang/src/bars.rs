//! Builds bars of a timeframe from shorter bars. Intraday bars are aligned to the session open,
//! the last bar of a session closes at the session close, and an interval without trades gives
//! no bar.

use nalgo_charts_time::{Date, Timestamp};

use crate::tree::Timeframe;

/// A bar of the input timeframe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseBar {
    /// Open time.
    pub start: Timestamp,
    /// Close time.
    pub end: Timestamp,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Volume.
    pub volume: f64,
    /// Open interest, when reported.
    pub oi: Option<f64>,
}

impl BaseBar {
    // Takes in the bar after it; the close time is the bucket's
    fn join(&mut self, next: &Self) {
        self.high = self.high.max(next.high);
        self.low = self.low.min(next.low);
        self.close = next.close;
        self.volume += next.volume;
        self.oi = next.oi.or(self.oi);
    }
}

/// The session a base bar belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    /// Exchange date.
    pub date: Date,
    /// Open.
    pub open: Timestamp,
    /// Close.
    pub close: Timestamp,
    /// Date of the session after it.
    pub next: Date,
}

/// A bar of the output timeframe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuiltBar {
    /// Session date of its last input bar.
    pub session: Date,
    /// The bar.
    pub bar: BaseBar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Building {
    key: (i64, i64),
    end: Option<Timestamp>,
    built: BuiltBar,
}

/// A bucket's key, start and close time (unknown until the bucket's last session).
type Bucket = ((i64, i64), Timestamp, Option<Timestamp>);

/// Aggregates base bars into one timeframe.
#[derive(Clone, Debug)]
pub struct Aggregator {
    timeframe: Timeframe,
    current: Option<Building>,
}

impl Aggregator {
    /// An aggregator for a timeframe; ticks pass through one bar each.
    pub fn new(timeframe: Timeframe) -> Self {
        Self {
            timeframe,
            current: None,
        }
    }

    // Bucket key and close time; a bucket of whole sessions closes with its last one
    fn bucket(&self, bar: &BaseBar, s: &SessionInfo) -> Bucket {
        let day = i64::from(s.date.epoch_days());
        if let Some(bucket) = self.timeframe.bucket_of(s.date) {
            let last = self.timeframe.bucket_of(s.next) != Some(bucket);
            return ((bucket, 0), s.open, last.then_some(s.close));
        }
        let Some(len) = self.timeframe.intraday_seconds() else {
            return ((day, bar.start.ms()), bar.start, Some(bar.end));
        };
        let k = bar.start.seconds_since(s.open).div_euclid(len.max(1));
        let start = s.open.plus_seconds(k * len);
        let end = start.plus_seconds(len);
        // Bars before the open or after the close keep their whole length
        let end = if start < s.close && s.close < end {
            s.close
        } else {
            end
        };
        ((day, k), start, Some(end))
    }

    /// Adds a base bar; returns the bars it closed, oldest first.
    pub fn push(&mut self, bar: &BaseBar, session: &SessionInfo) -> Vec<BuiltBar> {
        let mut closed = Vec::new();
        // Most bars fall in the bucket before them, whose span is known
        if let Some(c) = self.current.as_mut()
            && self.timeframe.intraday_seconds().is_some()
            && c.built.session == session.date
            && let Some(end) = c.end
            && c.built.bar.start <= bar.start
            && bar.start < end
        {
            c.built.bar.join(bar);
            if bar.end >= end {
                closed.push(c.built);
                self.current = None;
            }
            return closed;
        }
        let (key, start, end) = self.bucket(bar, session);
        match self.current.as_mut() {
            Some(c) if c.key == key => {
                let b = &mut c.built.bar;
                b.join(bar);
                c.built.session = session.date;
                if let Some(e) = end {
                    c.end = Some(e);
                    b.end = e;
                }
            }
            _ => {
                if let Some(old) = self.current.take() {
                    closed.push(old.built);
                }
                self.current = Some(Building {
                    key,
                    end,
                    built: BuiltBar {
                        session: session.date,
                        bar: BaseBar {
                            start,
                            end: end.unwrap_or(bar.end),
                            ..*bar
                        },
                    },
                });
            }
        }
        if let Some(c) = self.current
            && c.end.is_some_and(|e| bar.end >= e)
        {
            closed.push(c.built);
            self.current = None;
        }
        closed
    }

    /// The bar being built, before it closes.
    pub fn forming(&self) -> Option<BuiltBar> {
        self.current.map(|c| c.built)
    }

    /// Closes the forming bar once its close time has passed.
    pub fn flush(&mut self, now: Timestamp) -> Option<BuiltBar> {
        let c = self.current?;
        if c.end.is_some_and(|e| now >= e) {
            self.current = None;
            return Some(c.built);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgo_charts_time::Zone;

    fn on(day: u8) -> Date {
        Date::new(2026, 10, day).unwrap()
    }

    fn t(h: i64, m: i64) -> Timestamp {
        Zone::UTC.moment(on(5), h * 3_600 + m * 60)
    }

    fn session() -> SessionInfo {
        SessionInfo {
            date: on(5),
            open: t(9, 15),
            close: t(15, 30),
            next: on(6),
        }
    }

    fn minute(h: i64, m: i64, price: f64) -> BaseBar {
        BaseBar {
            start: t(h, m),
            end: t(h, m).plus_seconds(60),
            open: price,
            high: price + 1.0,
            low: price - 1.0,
            close: price,
            volume: 10.0,
            oi: None,
        }
    }

    #[test]
    fn five_minute_bars_align_to_the_open_and_close_on_their_last_minute() {
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 5 });
        let s = session();
        for m in 15..19 {
            assert!(agg.push(&minute(9, m, m as f64), &s).is_empty());
        }
        let closed = agg.push(&minute(9, 19, 19.0), &s);
        assert_eq!(closed.len(), 1);
        let b = closed[0].bar;
        assert_eq!(
            (b.start, b.end, b.open, b.close, b.high, b.low, b.volume),
            (t(9, 15), t(9, 20), 15.0, 19.0, 20.0, 14.0, 50.0)
        );
    }

    #[test]
    fn a_gap_closes_the_bar_when_a_later_bucket_starts_and_the_last_bar_is_short() {
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 25 });
        let s = session();
        agg.push(&minute(9, 15, 1.0), &s);
        let closed = agg.push(&minute(9, 45, 2.0), &s);
        assert_eq!(closed[0].bar.end, t(9, 40));
        assert_eq!(agg.flush(t(10, 0)), None);
        assert!(agg.flush(t(10, 5)).is_some());
        agg.push(&minute(15, 29, 3.0), &s);
        assert!(agg.current.is_none());
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 25 });
        let closed = agg.push(&minute(15, 29, 3.0), &s);
        assert_eq!(
            (closed[0].bar.start, closed[0].bar.end),
            (t(15, 5), t(15, 30))
        );
    }

    #[test]
    fn week_bars_close_on_the_last_session_of_the_week() {
        let mut agg = Aggregator::new(Timeframe::Weeks { n: 1 });
        let mut s = session();
        let day = |p: f64| BaseBar {
            start: t(9, 15),
            end: t(15, 30),
            ..minute(9, 15, p)
        };
        assert!(agg.push(&day(1.0), &s).is_empty());
        s.next = on(12);
        let closed = agg.push(&day(2.0), &s);
        assert_eq!((closed[0].bar.open, closed[0].bar.close), (1.0, 2.0));
    }
}
