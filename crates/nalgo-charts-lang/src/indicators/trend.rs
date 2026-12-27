//! Trend indicators: SuperTrend, Parabolic SAR, Ichimoku and linear regression.

use std::collections::VecDeque;

use super::volatility::AtrCore;
use super::window::Window;
use super::{Bar, Indicator, Input, set};
use crate::ir::Value;

/// `supertrend(series, n, mult)`: line and direction (1 up, -1 down).
#[derive(Clone, Debug)]
pub(crate) struct Supertrend {
    atr: AtrCore,
    mult: f64,
    last_close: Option<f64>,
    state: Option<(f64, f64, f64)>,
}

impl Supertrend {
    pub(crate) fn new(n: usize, mult: f64) -> Self {
        Self {
            atr: AtrCore::new(n),
            mult,
            last_close: None,
            state: None,
        }
    }
}

impl Indicator for Supertrend {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..2).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        let prev_close = self.last_close.replace(bar.close);
        let Some(atr) = self.atr.update(bar) else {
            return;
        };
        let mid = (bar.high + bar.low) / 2.0;
        let (basic_upper, basic_lower) = (mid + self.mult * atr, mid - self.mult * atr);
        let (upper, lower, direction) = match (self.state, prev_close) {
            (Some((pu, pl, pd)), Some(pc)) => {
                let upper = if basic_upper < pu || pc > pu {
                    basic_upper
                } else {
                    pu
                };
                let lower = if basic_lower > pl || pc < pl {
                    basic_lower
                } else {
                    pl
                };
                let direction = if pd > 0.0 && bar.close < lower {
                    -1.0
                } else if pd < 0.0 && bar.close > upper {
                    1.0
                } else {
                    pd
                };
                (upper, lower, direction)
            }
            _ => (
                basic_upper,
                basic_lower,
                if bar.close >= mid { 1.0 } else { -1.0 },
            ),
        };
        self.state = Some((upper, lower, direction));
        set(out, 0, Some(if direction > 0.0 { lower } else { upper }));
        set(out, 1, Some(direction));
    }
}

/// `psar(series, start, step, max)`: the parabolic stop and reverse of J. Welles Wilder, "New
/// Concepts in Technical Trading Systems" (1978).
#[derive(Clone, Debug)]
pub(crate) struct Psar {
    start: f64,
    step: f64,
    max: f64,
    previous: Option<Bar>,
    trade: Option<Trade>,
}

/// The side Wilder's system is on and the stop it carries into the next bar.
#[derive(Clone, Copy, Debug)]
struct Trade {
    long: bool,
    stop: f64,
    // Highest high of a long or lowest low of a short since it was entered
    best: f64,
    factor: f64,
}

impl Psar {
    pub(crate) fn new(start: f64, step: f64, max: f64) -> Self {
        Self {
            start,
            step,
            max,
            previous: None,
            trade: None,
        }
    }

    fn enter(&self, long: bool, stop: f64, bar: &Bar) -> Trade {
        Trade {
            long,
            stop,
            best: if long { bar.high } else { bar.low },
            factor: self.start,
        }
    }
}

impl Indicator for Psar {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        set(out, 0, None);
        let Some(bar) = input.bar else { return };
        let Some(before) = self.previous.replace(*bar) else {
            return;
        };
        // The book leaves the first side open; the direction of the first close decides it
        let mut t = self.trade.unwrap_or_else(|| {
            let long = bar.close > before.close;
            self.enter(long, if long { before.low } else { before.high }, bar)
        });
        // A stop never lies inside the last two bars, so the pair bounds this stop and the next
        let (low, high) = (before.low.min(bar.low), before.high.max(bar.high));
        let hit = if t.long {
            bar.low < t.stop
        } else {
            bar.high > t.stop
        };
        if hit {
            let stop = if t.long {
                t.best.max(high)
            } else {
                t.best.min(low)
            };
            t = self.enter(!t.long, stop, bar);
        } else if (t.long && bar.high > t.best) || (!t.long && bar.low < t.best) {
            t.best = if t.long { bar.high } else { bar.low };
            t.factor = (t.factor + self.step).min(self.max);
        }
        set(out, 0, Some(t.stop));
        let next = t.stop + t.factor * (t.best - t.stop);
        t.stop = if t.long {
            next.min(low)
        } else {
            next.max(high)
        };
        self.trade = Some(t);
    }
}

/// `ichimoku(series, tenkan, kijun, senkou)`: tenkan, kijun, span_a, span_b.
#[derive(Clone, Debug)]
pub(crate) struct Ichimoku {
    lengths: [usize; 3],
    highs: Window,
    lows: Window,
    spans: VecDeque<(Option<f64>, Option<f64>)>,
}

impl Ichimoku {
    pub(crate) fn new(tenkan: usize, kijun: usize, senkou: usize) -> Self {
        let longest = tenkan.max(kijun).max(senkou).max(1);
        Self {
            lengths: [tenkan.max(1), kijun.max(1), senkou.max(1)],
            highs: Window::new(longest),
            lows: Window::new(longest),
            spans: VecDeque::with_capacity(kijun + 2),
        }
    }

    fn mid(&self, n: usize) -> Option<f64> {
        if self.highs.len() < n {
            return None;
        }
        let high = self
            .highs
            .iter()
            .rev()
            .take(n)
            .fold(f64::NEG_INFINITY, f64::max);
        let low = self.lows.iter().rev().take(n).fold(f64::INFINITY, f64::min);
        Some((high + low) / 2.0)
    }
}

impl Indicator for Ichimoku {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..4).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        self.highs.push(bar.high);
        self.lows.push(bar.low);
        let [tenkan_n, kijun_n, senkou_n] = self.lengths;
        let tenkan = self.mid(tenkan_n);
        let kijun = self.mid(kijun_n);
        let span_a = tenkan.zip(kijun).map(|(t, k)| (t + k) / 2.0);
        self.spans.push_back((span_a, self.mid(senkou_n)));
        if self.spans.len() > kijun_n + 1 {
            self.spans.pop_front();
        }
        set(out, 0, tenkan);
        set(out, 1, kijun);
        if self.spans.len() == kijun_n + 1
            && let Some((a, b)) = self.spans.front()
        {
            set(out, 2, *a);
            set(out, 3, *b);
        }
    }
}

/// `linreg(x, n)` and `linreg_slope(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Linreg {
    window: Window,
    slope: bool,
}

impl Linreg {
    pub(crate) fn new(n: usize, slope: bool) -> Self {
        Self {
            window: Window::new(n),
            slope,
        }
    }
}

impl Indicator for Linreg {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.window.push(x);
        let value = self.window.full().then(|| {
            let (end, slope) = self.window.regression();
            if self.slope { slope } else { end }
        });
        set(out, 0, value);
    }
}
