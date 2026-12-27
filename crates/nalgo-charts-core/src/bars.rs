//! The chart's bars: loaded history plus the forming bar that live ticks build.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::calendar::Calendar;
use crate::order::sort_by_key;
use crate::step::{Place, Step};

pub use nalgo_charts_time::DAY_MS;
/// Largest bar index `Bars::time_at` reads, far past any chart and inside `i64` times.
const MAX_FRACTIONAL_INDEX: f64 = 1e9;

/// One bar, times in milliseconds since the epoch (UTC).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// Open time.
    pub time: i64,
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
}

/// What a tick did to the bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TickEffect {
    /// Older than the forming bar, or not a price; nothing changed.
    #[default]
    Ignored,
    /// The forming bar moved.
    Updated,
    /// The forming bar closed and a new one opened.
    Opened,
}

/// Bars of one instrument and timeframe, oldest first.
#[derive(Clone, Debug)]
pub struct Bars {
    period_ms: i64,
    step: Step,
    bars: Vec<Bar>,
    // Whether the last bar is still forming
    forming: bool,
    // Open time of the running session, so intraday buckets line up with the exchange open
    session_open: Option<i64>,
    // Trades in the newest bar of a chart that counts them
    trades: u32,
    // Whether bars may share an open time, as bars of trades do and bricks
    shared: bool,
}

impl Bars {
    /// No bars yet, for a timeframe of this length.
    pub fn new(period_ms: i64) -> Self {
        Self {
            period_ms: period_ms.max(1),
            step: Step::Fixed(period_ms.max(1)),
            bars: Vec::new(),
            forming: false,
            session_open: None,
            trades: 0,
            shared: false,
        }
    }

    /// The same timeframe and session without its bars, which may share an open time.
    pub fn bricks(&self) -> Self {
        Self {
            shared: true,
            ..self.emptied()
        }
    }

    /// The same timeframe and session without its bars.
    pub(crate) fn emptied(&self) -> Self {
        Self {
            step: self.step.clone(),
            session_open: self.session_open,
            shared: self.shared,
            ..Self::new(self.period_ms)
        }
    }

    // Lets bars follow what the timeframe says: a time, trades or the exchange's calendar
    pub(crate) fn set_calendar(&mut self, timeframe: &str, calendar: &Arc<Calendar>) {
        self.step = Step::of(timeframe, self.period_ms, calendar);
        self.shared |= matches!(self.step, Step::Trades(..));
    }

    pub(crate) fn step(&self) -> &Step {
        &self.step
    }

    /// Opening time of the bar a trade at `at_ms` belongs to, counted on from a bar that opened
    /// at `open`; `None` before that bar.
    pub fn open_after(&self, open: i64, at_ms: i64) -> Option<i64> {
        match self.step.place(open, at_ms) {
            Place::Before => None,
            Place::Inside => Some(open),
            Place::Later(next) => Some(next),
        }
    }

    /// Most ms a mark inside a bar may lie after its open without reaching the next bar.
    pub fn room(&self) -> i64 {
        match self.step {
            Step::Trades(..) => 0,
            _ => self.period_ms - 1,
        }
    }

    /// Sets how many trades the forming bar holds, on a chart whose bars count them; a loaded
    /// bar is taken to hold one.
    pub fn set_trades(&mut self, trades: u32) {
        self.trades = trades.max(1);
    }

    /// Timeframe length in milliseconds.
    pub fn period_ms(&self) -> i64 {
        self.period_ms
    }

    /// Replaces every bar, sorted and without duplicate times, which only bars of trades may have;
    /// `last_forming` marks the newest as the bar ticks build on.
    pub fn load(&mut self, mut bars: Vec<Bar>, last_forming: bool) {
        bars.retain(valid);
        sort_by_key(&mut bars, |b| b.time);
        // A repeated open time keeps the later copy, which the API sends as the fresher one
        if !self.shared {
            bars.reverse();
            bars.dedup_by_key(|b| b.time);
            bars.reverse();
        }
        self.trades = 1;
        self.forming = last_forming && !bars.is_empty();
        self.bars = bars;
    }

    /// Takes a fresh copy of the newest stretch: bars before it stay, its bars replace the ones
    /// held, and a bar opened after it stays the newest. False, with nothing changed, when it
    /// starts after the newest bar held, so bars between the two would be missing.
    pub fn catch_up(&mut self, mut fresh: Vec<Bar>, last_forming: bool) -> bool {
        fresh.retain(valid);
        let (Some(first), Some(newest)) = (
            fresh.iter().map(|b| b.time).min(),
            self.bars.last().map(|b| b.time),
        ) else {
            return false;
        };
        if first > newest {
            return false;
        }
        let last = fresh.iter().map(|b| b.time).max().unwrap_or(first);
        let forming = if newest > last {
            self.forming
        } else {
            last_forming
        };
        let trades = if newest > last { self.trades } else { 1 };
        // Bars of trades can start or end a copy among others of one millisecond; those that the
        // copy lacks stay
        let lacks = |time: i64| {
            let of = |bars: &[Bar]| bars.iter().filter(|b| b.time == time).count();
            of(&self.bars).saturating_sub(of(&fresh))
        };
        let (before, after) = match (self.shared, last > first) {
            (false, _) => (0, 0),
            (true, false) => (lacks(first), 0),
            (true, true) => (lacks(first), lacks(last)),
        };
        let from = self.bars.partition_point(|b| b.time < first) + before;
        let to = self.bars.partition_point(|b| b.time <= last) - after;
        let older = self.bars.get(..from).unwrap_or_default();
        let newer = self.bars.get(to.max(from)..).unwrap_or_default();
        let bars = [older, &fresh, newer].concat();
        self.load(bars, forming);
        self.trades = trades;
        true
    }

    /// Adds older bars before the first one, as scrolling back loads them.
    pub fn prepend(&mut self, older: Vec<Bar>) -> usize {
        let first = self.bars.first().map_or(i64::MAX, |b| b.time);
        let mut older: Vec<Bar> = older
            .into_iter()
            .filter(|b| valid(b) && (b.time < first || self.shared && b.time == first))
            .collect();
        sort_by_key(&mut older, |b| b.time);
        if self.shared {
            // Bars of the first millisecond that both hold are taken once
            let most = older.iter().rev().take_while(|b| b.time == first).count();
            let both = (1..=most.min(self.bars.len()))
                .rev()
                .find(|n| older.get(older.len() - n..) == self.bars.get(..*n));
            older.truncate(older.len() - both.unwrap_or(0));
        } else {
            older.dedup_by_key(|b| b.time);
        }
        let added = older.len();
        older.append(&mut self.bars);
        self.bars = older;
        added
    }

    /// Keeps the first `n` bars, all closed when any were cut.
    pub fn truncate(&mut self, n: usize) {
        if n < self.bars.len() {
            self.bars.truncate(n);
            self.forming = false;
        }
    }

    /// Appends a closed bar after the last one; false when it is not newer or not usable.
    pub fn push_closed(&mut self, bar: Bar) -> bool {
        let old = |b: &Bar| b.time > bar.time || (b.time == bar.time && !self.shared);
        if !valid(&bar) || self.bars.last().is_some_and(old) {
            return false;
        }
        self.bars.push(bar);
        self.forming = false;
        true
    }

    /// Puts `bar` in the newest bar's place, for a series built from other bars.
    pub fn replace_last(&mut self, bar: Bar) {
        if let Some(last) = self.bars.last_mut().filter(|_| valid(&bar)) {
            *last = bar;
        }
    }

    /// Sets the open time of the running session; ticks bucket from it.
    pub fn set_session_open(&mut self, open_ms: Option<i64>) {
        self.session_open = open_ms;
    }

    /// Number of bars.
    pub fn len(&self) -> usize {
        self.bars.len()
    }

    /// Whether there are no bars.
    pub fn is_empty(&self) -> bool {
        self.bars.is_empty()
    }

    /// Every bar, oldest first.
    pub fn as_slice(&self) -> &[Bar] {
        &self.bars
    }

    /// A bar by index.
    pub fn get(&self, i: usize) -> Option<&Bar> {
        self.bars.get(i)
    }

    /// The newest bar.
    pub fn last(&self) -> Option<&Bar> {
        self.bars.last()
    }

    /// Bars that are closed; every bar but a forming last one.
    pub fn closed(&self) -> usize {
        if self.forming {
            self.bars.len().saturating_sub(1)
        } else {
            self.bars.len()
        }
    }

    /// Applies a trade: `volume` is what traded since the previous tick.
    pub fn tick(&mut self, at_ms: i64, price: f64, volume: f64) -> TickEffect {
        if !price.is_finite() {
            return TickEffect::Ignored;
        }
        let volume = if volume.is_finite() && volume > 0.0 {
            volume
        } else {
            0.0
        };
        let Some(last) = self.bars.last_mut() else {
            let time = match (&self.step, self.session_open) {
                (Step::Fixed(_), Some(_)) => self.bucket_from(at_ms, None),
                _ => self.step.first_open(at_ms),
            };
            return self.open(time, price, volume);
        };
        let place = match &self.step {
            Step::Trades(..) if at_ms < last.time => Place::Before,
            Step::Trades(most, _) if self.forming && self.trades < *most => Place::Inside,
            Step::Trades(..) => Place::Later(at_ms),
            step => step.place(last.time, at_ms),
        };
        match place {
            Place::Before => TickEffect::Ignored,
            Place::Inside if self.forming => {
                last.high = last.high.max(price);
                last.low = last.low.min(price);
                last.close = price;
                last.volume += volume;
                self.trades = self.trades.saturating_add(1);
                TickEffect::Updated
            }
            // A closed bar takes no more trades
            Place::Inside => TickEffect::Ignored,
            Place::Later(time) => {
                let last = last.time;
                let time = if matches!(self.step, Step::Fixed(_)) {
                    self.bucket_from(at_ms, Some(last))
                } else {
                    time
                };
                if time < last || (time == last && !self.shared) {
                    return TickEffect::Ignored;
                }
                self.open(time, price, volume)
            }
        }
    }

    fn open(&mut self, time: i64, price: f64, volume: f64) -> TickEffect {
        self.bars.push(fresh(time, price, volume));
        self.forming = true;
        self.trades = 1;
        TickEffect::Opened
    }

    // The open time of the bucket a trade falls in: counted from the session open when the trade
    // is in today's session, from the last bar otherwise, so gaps keep the bar grid
    fn bucket_from(&self, at_ms: i64, last: Option<i64>) -> i64 {
        let origin = match (self.session_open, last) {
            (Some(open), _) if at_ms >= open => open,
            (_, Some(last)) => last,
            (Some(open), None) => open,
            (None, None) => 0,
        };
        origin + (at_ms - origin).div_euclid(self.period_ms) * self.period_ms
    }

    /// Fractional bar index of a time: whole at bar opens, past the last bar in whole bars.
    pub fn index_of_time(&self, time: i64) -> f64 {
        let (Some(first), Some(last)) = (self.bars.first(), self.bars.last()) else {
            return 0.0;
        };
        let n = self.bars.len();
        if time >= last.time {
            return (n - 1) as f64 + self.step.count(last.time, time);
        }
        if time <= first.time {
            return self.step.count(first.time, time);
        }
        let i = self.bars.partition_point(|b| b.time <= time);
        // `i` is at least 1 and below `n` here, since first.time < time < last.time
        let (Some(a), Some(b)) = (self.bars.get(i - 1), self.bars.get(i)) else {
            return 0.0;
        };
        let span = (b.time - a.time).max(1) as f64;
        (i - 1) as f64 + ((time - a.time) as f64 / span).min(1.0)
    }

    /// The time at a fractional bar index, interpolated between the opens around it; the
    /// inverse of `index_of_time`. `None` without bars or for an index that is not finite.
    pub fn time_at(&self, index: f64) -> Option<i64> {
        if !index.is_finite() || index.abs() > MAX_FRACTIONAL_INDEX {
            return None;
        }
        let whole = index.floor();
        let start = self.time_of_index(whole as i64)?;
        let frac = index - whole;
        if frac == 0.0 {
            return Some(start);
        }
        let end = self.time_of_index(whole as i64 + 1)?;
        Some(start + ((end - start) as f64 * frac).round() as i64)
    }

    /// The open time of a bar index, extended in whole bars on either side of the bars.
    pub fn time_of_index(&self, index: i64) -> Option<i64> {
        let n = i64::try_from(self.bars.len()).ok()?;
        if n == 0 {
            return None;
        }
        if index < 0 {
            return Some(self.step.after(self.bars.first()?.time, index));
        }
        if index >= n {
            return Some(self.step.after(self.bars.last()?.time, index - n + 1));
        }
        self.bars.get(usize::try_from(index).ok()?).map(|b| b.time)
    }

    /// Lowest low and highest high of the bars in an index range, ends included.
    pub fn range(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        let slice = self
            .bars
            .get(from..=to.min(self.bars.len().checked_sub(1)?))?;
        slice.iter().fold(None, |acc, b| match acc {
            None => Some((b.low, b.high)),
            Some((lo, hi)) => Some((f64::min(lo, b.low), f64::max(hi, b.high))),
        })
    }
}

fn valid(b: &Bar) -> bool {
    [b.open, b.high, b.low, b.close]
        .iter()
        .all(|v| v.is_finite())
        && b.high >= b.low
}

fn fresh(time: i64, price: f64, volume: f64) -> Bar {
    Bar {
        time,
        open: price,
        high: price,
        low: price,
        close: price,
        volume,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn bar(time: i64, close: f64) -> Bar {
        Bar {
            time,
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 10.0,
        }
    }

    #[test]
    fn load_sorts_drops_bad_rows_and_keeps_the_later_duplicate() {
        let mut bars = Bars::new(MIN);
        let mut broken = bar(3 * MIN, 1.0);
        broken.high = f64::NAN;
        bars.load(
            vec![bar(2 * MIN, 2.0), bar(MIN, 1.0), bar(2 * MIN, 5.0), broken],
            true,
        );
        let closes: Vec<f64> = bars.as_slice().iter().map(|b| b.close).collect();
        assert_eq!(closes, vec![1.0, 5.0]);
        assert_eq!(bars.closed(), 1);
    }

    #[test]
    fn ticks_update_the_forming_bar_then_open_the_next() {
        let mut bars = Bars::new(MIN);
        bars.load(vec![bar(0, 100.0)], true);
        assert_eq!(bars.tick(30_000, 103.0, 2.0), TickEffect::Updated);
        assert_eq!(bars.tick(40_000, 98.0, 1.0), TickEffect::Updated);
        let last = *bars.last().unwrap();
        assert_eq!(
            (last.high, last.low, last.close, last.volume),
            (103.0, 98.0, 98.0, 13.0)
        );
        assert_eq!(bars.tick(-1, 1.0, 0.0), TickEffect::Ignored);
        assert_eq!(bars.tick(50_000, f64::NAN, 1.0), TickEffect::Ignored);
        assert_eq!(bars.tick(3 * MIN + 5, 99.0, 1.0), TickEffect::Opened);
        assert_eq!(bars.last().unwrap().time, 3 * MIN);
        assert_eq!((bars.len(), bars.closed()), (2, 1));
    }

    #[test]
    fn a_closed_last_bar_opens_a_new_bar_on_the_first_tick() {
        let mut bars = Bars::new(MIN);
        bars.load(vec![bar(0, 100.0)], false);
        assert_eq!(bars.closed(), 1);
        assert_eq!(bars.tick(70_000, 101.0, 1.0), TickEffect::Opened);
        assert_eq!(bars.last().unwrap().time, MIN);
    }

    #[test]
    fn buckets_follow_the_session_open_across_a_night() {
        // 25 minute bars: the session opens at 9:15, a bar grid from the last bar would not
        let period = 25 * MIN;
        let close_bar = 6 * 60 * MIN + 5 * MIN;
        let next_open = 24 * 60 * MIN + 15 * MIN;
        let mut bars = Bars::new(period);
        bars.load(vec![bar(close_bar, 100.0)], false);
        bars.set_session_open(Some(next_open));
        assert_eq!(
            bars.tick(next_open + 30 * MIN, 101.0, 1.0),
            TickEffect::Opened
        );
        assert_eq!(bars.last().unwrap().time, next_open + 25 * MIN);
    }

    fn of(timeframe: &str, period: i64) -> Bars {
        let mut bars = Bars::new(period);
        bars.set_calendar(timeframe, &Arc::new(Calendar::default()));
        bars
    }

    #[test]
    fn a_day_takes_trades_until_its_date_ends_and_then_the_next_opens() {
        let mut bars = of("1d", DAY_MS);
        bars.load(vec![bar(0, 100.0)], true);
        assert_eq!(bars.tick(DAY_MS - 1, 105.0, 1.0), TickEffect::Updated);
        assert_eq!(bars.tick(DAY_MS * 3 + 5, 106.0, 1.0), TickEffect::Opened);
        assert_eq!(bars.last().unwrap().time, DAY_MS * 3);
        assert_eq!(bars.closed(), 1);
        // A day loaded as closed keeps its close
        bars.load(vec![bar(0, 100.0)], false);
        assert_eq!(bars.tick(DAY_MS - 1, 105.0, 1.0), TickEffect::Ignored);
        assert_eq!(bars.tick(DAY_MS, 105.0, 1.0), TickEffect::Opened);
    }

    #[test]
    fn bars_of_trades_close_on_their_count_and_share_a_millisecond() {
        let mut bars = of("3t", 1_000);
        for (i, price) in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].into_iter().enumerate() {
            let opened = bars.tick(50, price, 1.0) == TickEffect::Opened;
            assert_eq!(opened, i % 3 == 0, "{i}");
        }
        let closes: Vec<_> = bars.as_slice().iter().map(|b| (b.time, b.close)).collect();
        assert_eq!(closes, [(50, 3.0), (50, 6.0), (50, 7.0)]);
        assert_eq!(bars.tick(49, 1.0, 1.0), TickEffect::Ignored);
        // A loaded bar with two trades takes one more
        bars.load(vec![bar(50, 1.0), bar(50, 2.0)], true);
        assert_eq!(bars.len(), 2);
        bars.set_trades(2);
        assert_eq!(bars.tick(60, 3.0, 1.0), TickEffect::Updated);
        assert_eq!(bars.tick(60, 4.0, 1.0), TickEffect::Opened);
    }

    #[test]
    fn pages_and_copies_join_inside_a_shared_millisecond() {
        let closes = |b: &Bars| b.as_slice().iter().map(|b| b.close).collect::<Vec<_>>();
        let mut bars = of("tick", 1);
        bars.load(vec![bar(10, 3.0), bar(10, 4.0), bar(11, 5.0)], false);
        assert!(bars.push_closed(bar(11, 6.0)));
        // One page ends before the bars held, the other repeats the first of them
        let mut copy = bars.clone();
        assert_eq!(copy.prepend(vec![bar(9, 1.0), bar(10, 2.0)]), 2);
        assert_eq!(closes(&copy), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(
            bars.prepend(vec![bar(9, 1.0), bar(10, 2.0), bar(10, 3.0)]),
            2
        );
        assert_eq!(closes(&bars), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        // A fresh copy from the middle of one millisecond to the middle of another
        assert!(bars.catch_up(vec![bar(10, 4.0), bar(11, 5.5)], false));
        assert_eq!(closes(&bars), [1.0, 2.0, 3.0, 4.0, 5.5, 6.0]);
        assert_eq!(bars.index_of_time(10), 3.0);
        assert_eq!(bars.time_at(1.5), Some(10));
    }

    #[test]
    fn a_bar_can_last_a_millisecond() {
        let mut bars = of("1ms", 1);
        for at in [5, 5, 6, 9] {
            bars.tick(at, at as f64, 1.0);
        }
        let times: Vec<_> = bars.as_slice().iter().map(|b| b.time).collect();
        assert_eq!(times, [5, 6, 9]);
        assert_eq!(bars.time_of_index(4), Some(11));
    }

    #[test]
    fn times_map_to_fractional_indexes_and_back() {
        let mut bars = Bars::new(MIN);
        bars.load(vec![bar(0, 1.0), bar(MIN, 1.0), bar(5 * MIN, 1.0)], false);
        assert_eq!(bars.index_of_time(MIN), 1.0);
        assert_eq!(bars.index_of_time(3 * MIN), 1.5);
        assert_eq!(bars.index_of_time(7 * MIN), 4.0);
        assert_eq!(bars.index_of_time(-2 * MIN), -2.0);
        assert_eq!(bars.time_of_index(2), Some(5 * MIN));
        assert_eq!(bars.time_of_index(4), Some(7 * MIN));
        assert_eq!(bars.time_of_index(-1), Some(-MIN));
        assert_eq!(Bars::new(MIN).time_of_index(0), None);
    }

    #[test]
    fn prepend_keeps_only_older_bars() {
        let mut bars = Bars::new(MIN);
        bars.load(vec![bar(5 * MIN, 1.0)], false);
        let added = bars.prepend(vec![bar(5 * MIN, 9.0), bar(MIN, 2.0), bar(2 * MIN, 3.0)]);
        assert_eq!(added, 2);
        let times: Vec<i64> = bars.as_slice().iter().map(|b| b.time).collect();
        assert_eq!(times, vec![MIN, 2 * MIN, 5 * MIN]);
    }

    #[test]
    fn range_spans_lows_and_highs() {
        let mut bars = Bars::new(MIN);
        bars.load(
            vec![bar(0, 10.0), bar(MIN, 20.0), bar(2 * MIN, 15.0)],
            false,
        );
        assert_eq!(bars.range(0, 1), Some((9.0, 21.0)));
        assert_eq!(bars.range(1, 99), Some((14.0, 21.0)));
        assert_eq!(bars.range(5, 9), None);
    }

    #[test]
    fn time_at_interpolates_between_opens_and_inverts_index_of_time() {
        let mut bars = Bars::new(MIN);
        bars.load(vec![bar(0, 1.0), bar(MIN, 1.0), bar(10 * MIN, 1.0)], true);
        assert_eq!(bars.time_at(1.0), Some(MIN));
        assert_eq!(bars.time_at(0.5), Some(MIN / 2));
        assert_eq!(bars.time_at(1.5), Some(MIN + 9 * MIN / 2));
        assert_eq!(bars.time_at(3.25), Some(10 * MIN + MIN + MIN / 4));
        assert_eq!(bars.time_at(-1.5), Some(-MIN - MIN / 2));
        for index in [-2.75, 0.3, 1.9, 2.0, 4.6] {
            let time = bars.time_at(index).unwrap();
            assert!((bars.index_of_time(time) - index).abs() < 1e-6, "{index}");
        }
        assert_eq!(bars.time_at(f64::NAN), None);
        assert_eq!(bars.time_at(1e12), None);
        assert_eq!(Bars::new(MIN).time_at(0.0), None);
    }
}
