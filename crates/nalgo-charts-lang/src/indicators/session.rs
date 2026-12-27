//! Volume and session indicators. A session counts only when it was seen from its first bar:
//! the first session in a run's history usually starts mid-way and is left out.

use nalgo_charts_time::Date;

use super::window::{Window, ratio};
use super::{Bar, Indicator, Input, set};
use crate::catalog::Func;
use crate::ir::Value;

/// Open, high, low and close of one session so far.
#[derive(Clone, Copy, Debug)]
struct Ohlc {
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    complete: bool,
}

/// Tracks the current and previous sessions of a series.
#[derive(Clone, Debug, Default)]
struct Sessions {
    date: Option<Date>,
    current: Option<Ohlc>,
    previous: Option<Ohlc>,
}

impl Sessions {
    /// Takes a bar; true when it starts a new session.
    fn update(&mut self, bar: &Bar) -> bool {
        let new = self.date != Some(bar.session);
        if new {
            let seen_before = self.date.is_some();
            self.previous = self.current.take();
            self.current = Some(Ohlc {
                open: bar.open,
                high: bar.high,
                low: bar.low,
                close: bar.close,
                complete: seen_before || bar.open_offset <= 0,
            });
            self.date = Some(bar.session);
        } else if let Some(c) = self.current.as_mut() {
            c.high = c.high.max(bar.high);
            c.low = c.low.min(bar.low);
            c.close = bar.close;
        }
        new
    }

    fn today(&self) -> Option<Ohlc> {
        self.current.filter(|s| s.complete)
    }

    fn yesterday(&self) -> Option<Ohlc> {
        self.previous.filter(|s| s.complete)
    }
}

/// `vwap(series)`, restarting each session.
#[derive(Clone, Debug, Default)]
pub(crate) struct Vwap {
    sessions: Sessions,
    price_volume: f64,
    volume: f64,
}

impl Indicator for Vwap {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        if self.sessions.update(bar) {
            self.price_volume = 0.0;
            self.volume = 0.0;
        }
        self.price_volume += bar.typical() * bar.volume;
        self.volume += bar.volume;
        let value = self
            .sessions
            .today()
            .and_then(|_| ratio(self.price_volume, self.volume));
        set(out, 0, value);
    }
}

/// `obv(series)`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Obv {
    prev: Option<f64>,
    total: f64,
}

impl Indicator for Obv {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        let Some(prev) = self.prev.replace(bar.close) else {
            set(out, 0, None);
            return;
        };
        if bar.close > prev {
            self.total += bar.volume;
        } else if bar.close < prev {
            self.total -= bar.volume;
        }
        set(out, 0, Some(self.total));
    }
}

fn money_flow(bar: &Bar) -> f64 {
    let range = bar.high - bar.low;
    if range == 0.0 {
        return 0.0;
    }
    ((bar.close - bar.low) - (bar.high - bar.close)) / range * bar.volume
}

/// `ad(series)`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ad(f64);

impl Indicator for Ad {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        self.0 += money_flow(bar);
        set(out, 0, Some(self.0));
    }
}

/// `cmf(series, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Cmf {
    flow: Window,
    volume: Window,
}

impl Cmf {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            flow: Window::new(n),
            volume: Window::new(n),
        }
    }
}

impl Indicator for Cmf {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        self.flow.push(money_flow(bar));
        self.volume.push(bar.volume);
        let value = self
            .flow
            .full()
            .then(|| ratio(self.flow.sum(), self.volume.sum()))
            .flatten();
        set(out, 0, value);
    }
}

/// Pivot formulas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PivotMethod {
    Classic,
    Fibonacci,
    Camarilla,
    Woodie,
}

/// `pivots(series, method)`: p, r1, r2, r3, s1, s2, s3 from the previous session.
#[derive(Clone, Debug)]
pub(crate) struct Pivots {
    method: PivotMethod,
    sessions: Sessions,
}

impl Pivots {
    pub(crate) fn new(method: &str) -> Self {
        let method = match method {
            "fibonacci" => PivotMethod::Fibonacci,
            "camarilla" => PivotMethod::Camarilla,
            "woodie" => PivotMethod::Woodie,
            _ => PivotMethod::Classic,
        };
        Self {
            method,
            sessions: Sessions::default(),
        }
    }
}

impl Indicator for Pivots {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..7).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        self.sessions.update(bar);
        let (Some(prev), Some(today)) = (self.sessions.yesterday(), self.sessions.current) else {
            return;
        };
        let (h, l, c) = (prev.high, prev.low, prev.close);
        let range = h - l;
        let classic = (h + l + c) / 3.0;
        let levels = match self.method {
            PivotMethod::Classic => [
                classic,
                2.0 * classic - l,
                classic + range,
                h + 2.0 * (classic - l),
                2.0 * classic - h,
                classic - range,
                l - 2.0 * (h - classic),
            ],
            PivotMethod::Fibonacci => [
                classic,
                classic + 0.382 * range,
                classic + 0.618 * range,
                classic + range,
                classic - 0.382 * range,
                classic - 0.618 * range,
                classic - range,
            ],
            PivotMethod::Camarilla => [
                classic,
                c + range * 1.1 / 12.0,
                c + range * 1.1 / 6.0,
                c + range * 1.1 / 4.0,
                c - range * 1.1 / 12.0,
                c - range * 1.1 / 6.0,
                c - range * 1.1 / 4.0,
            ],
            PivotMethod::Woodie => {
                let p = (h + l + 2.0 * today.open) / 4.0;
                [
                    p,
                    2.0 * p - l,
                    p + range,
                    h + 2.0 * (p - l),
                    2.0 * p - h,
                    p - range,
                    l - 2.0 * (h - p),
                ]
            }
        };
        for (i, level) in levels.into_iter().enumerate() {
            set(out, i, Some(level));
        }
    }
}

/// Session levels: today's open, high and low; the previous session's; the opening gap.
#[derive(Clone, Debug)]
pub(crate) struct Levels {
    func: Func,
    sessions: Sessions,
}

impl Levels {
    pub(crate) fn new(func: Func) -> Self {
        Self {
            func,
            sessions: Sessions::default(),
        }
    }
}

impl Indicator for Levels {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        self.sessions.update(bar);
        let (today, prev) = (self.sessions.today(), self.sessions.yesterday());
        let value = match self.func {
            Func::SessionOpen => today.map(|s| s.open),
            Func::SessionHigh => today.map(|s| s.high),
            Func::SessionLow => today.map(|s| s.low),
            Func::PrevSessionOpen => prev.map(|s| s.open),
            Func::PrevSessionHigh => prev.map(|s| s.high),
            Func::PrevSessionLow => prev.map(|s| s.low),
            Func::PrevSessionClose => prev.map(|s| s.close),
            Func::GapPct => match (self.sessions.current, prev) {
                (Some(t), Some(p)) => ratio(t.open - p.close, p.close),
                _ => None,
            },
            _ => None,
        };
        set(out, 0, value);
    }
}

/// `range_high(series, first)` and `range_low(series, first)`: the opening range.
#[derive(Clone, Debug)]
pub(crate) struct Range {
    first_ms: i64,
    high: bool,
    sessions: Sessions,
    extreme: Option<f64>,
}

impl Range {
    pub(crate) fn new(first_ms: i64, high: bool) -> Self {
        Self {
            first_ms,
            high,
            sessions: Sessions::default(),
            extreme: None,
        }
    }
}

impl Indicator for Range {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        if self.sessions.update(bar) {
            self.extreme = None;
        }
        if bar.open_offset < self.first_ms {
            let x = if self.high { bar.high } else { bar.low };
            self.extreme = Some(match self.extreme {
                Some(e) if self.high => e.max(x),
                Some(e) => e.min(x),
                None => x,
            });
        }
        let ready = bar.close_offset >= self.first_ms && self.sessions.today().is_some();
        set(out, 0, if ready { self.extreme } else { None });
    }
}
