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
    // Input bars taken, which close a bar of trades
    taken: u32,
    built: BuiltBar,
}

/// A bucket's key, start and close time (unknown until the bucket's last session).
type Bucket = ((i64, i64), Timestamp, Option<Timestamp>);

/// Aggregates base bars into one timeframe.
#[derive(Clone, Debug)]
pub struct Aggregator {
    timeframe: Timeframe,
    // Input bars in a bar of trades
    inputs: u32,
    current: Option<Building>,
}

impl Aggregator {
    /// An aggregator for a timeframe from bars of `input`, which divides it.
    pub fn new(timeframe: Timeframe, input: Timeframe) -> Self {
        let inputs = match (timeframe, input) {
            (Timeframe::Ticks { n }, Timeframe::Ticks { n: each }) => n / each.max(1),
            _ => 1,
        };
        Self {
            timeframe,
            inputs: inputs.max(1),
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
        let Some(len) = self.timeframe.fixed_ms().map(|ms| ms.max(1)) else {
            return ((0, 0), bar.start, None);
        };
        if self.timeframe.intraday_ms().is_none() {
            let k = bar.start.ms().div_euclid(len);
            let start = Timestamp::from_ms(k * len).unwrap_or(bar.start);
            return ((k, 0), start, Some(start.plus_ms(len)));
        }
        let k = (bar.start.ms() - s.open.ms()).div_euclid(len);
        let start = s.open.plus_ms(k * len);
        let end = start.plus_ms(len);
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
            && self.timeframe.intraday_ms().is_some()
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
                c.taken += 1;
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
                    taken: 1,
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
        let full = |c: &Building| match self.timeframe {
            Timeframe::Ticks { .. } => c.taken >= self.inputs,
            _ => c.end.is_some_and(|e| bar.end >= e),
        };
        if let Some(c) = self.current
            && full(&c)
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

    const MINUTE: Timeframe = Timeframe::Minutes { n: 1 };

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
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 5 }, MINUTE);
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
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 25 }, MINUTE);
        let s = session();
        agg.push(&minute(9, 15, 1.0), &s);
        let closed = agg.push(&minute(9, 45, 2.0), &s);
        assert_eq!(closed[0].bar.end, t(9, 40));
        assert_eq!(agg.flush(t(10, 0)), None);
        assert!(agg.flush(t(10, 5)).is_some());
        agg.push(&minute(15, 29, 3.0), &s);
        assert!(agg.current.is_none());
        let mut agg = Aggregator::new(Timeframe::Minutes { n: 25 }, MINUTE);
        let closed = agg.push(&minute(15, 29, 3.0), &s);
        assert_eq!(
            (closed[0].bar.start, closed[0].bar.end),
            (t(15, 5), t(15, 30))
        );
    }

    #[test]
    fn week_bars_close_on_the_last_session_of_the_week() {
        let mut agg = Aggregator::new(Timeframe::Weeks { n: 1 }, MINUTE);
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

    #[test]
    fn a_bar_of_trades_counts_the_bars_it_takes() {
        let ticks = |n| Timeframe::Ticks { n };
        let mut agg = Aggregator::new(ticks(6), ticks(2));
        let mut closed = Vec::new();
        // All in one millisecond
        for price in [1.0, 5.0, 3.0, 7.0] {
            let mut b = minute(10, 0, price);
            b.end = b.start;
            closed.extend(agg.push(&b, &session()));
        }
        assert_eq!(closed.len(), 1);
        let b = closed[0].bar;
        assert_eq!(
            (b.open, b.high, b.low, b.close, b.volume),
            (1.0, 6.0, 0.0, 3.0, 30.0)
        );
        assert_eq!(agg.forming().unwrap().bar.open, 7.0);
    }

    #[test]
    fn a_fixed_bar_over_a_day_runs_on_through_the_nights() {
        let mut agg = Aggregator::new(Timeframe::Hours { n: 36 }, MINUTE);
        let base = Timestamp::from_ms(0).unwrap();
        let mut closed = Vec::new();
        for hour in 0..80 {
            let start = base.plus_seconds(hour * 3_600);
            let bar = BaseBar {
                start,
                end: start.plus_seconds(3_600),
                ..minute(10, 0, hour as f64)
            };
            closed.extend(agg.push(&bar, &session()));
        }
        let spans: Vec<_> = closed
            .iter()
            .map(|c| (c.bar.start.seconds() / 3_600, c.bar.end.seconds() / 3_600))
            .collect();
        assert_eq!(spans, [(0, 36), (36, 72)]);
        assert_eq!(closed[1].bar.close, 71.0);
    }
}
