//! Volatility measures and bands.

use super::window::{Smoother, Window, ratio};
use super::{Bar, Indicator, Input, set};
use crate::ir::Value;

/// True range against the previous close; `None` on the first bar.
#[derive(Clone, Debug, Default)]
pub(crate) struct TrueRangeCore {
    prev_close: Option<f64>,
}

impl TrueRangeCore {
    pub(crate) fn update(&mut self, bar: &Bar) -> Option<f64> {
        let prev = self.prev_close.replace(bar.close)?;
        Some(
            (bar.high - bar.low)
                .max((bar.high - prev).abs())
                .max((bar.low - prev).abs()),
        )
    }
}

/// `tr(series)`.
#[derive(Clone, Debug, Default)]
pub(crate) struct TrueRange(TrueRangeCore);

impl Indicator for TrueRange {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        set(out, 0, input.bar.and_then(|b| self.0.update(b)));
    }
}

/// Average true range with Wilder smoothing.
#[derive(Clone, Debug)]
pub(crate) struct AtrCore {
    tr: TrueRangeCore,
    smooth: Smoother,
}

impl AtrCore {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            tr: TrueRangeCore::default(),
            smooth: Smoother::wilder(n),
        }
    }

    pub(crate) fn update(&mut self, bar: &Bar) -> Option<f64> {
        let tr = self.tr.update(bar)?;
        self.smooth.update(tr)
    }
}

/// `atr(series, n)` and `natr(series, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Atr {
    core: AtrCore,
    normalized: bool,
}

impl Atr {
    pub(crate) fn new(n: usize, normalized: bool) -> Self {
        Self {
            core: AtrCore::new(n),
            normalized,
        }
    }
}

impl Indicator for Atr {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        let atr = self.core.update(bar);
        let value = if self.normalized {
            atr.and_then(|a| ratio(a, bar.close))
        } else {
            atr
        };
        set(out, 0, value);
    }
}

/// `stdev(x, n)` and `variance(x, n)`, population.
#[derive(Clone, Debug)]
pub(crate) struct Deviation {
    window: Window,
    variance: bool,
}

impl Deviation {
    pub(crate) fn new(n: usize, variance: bool) -> Self {
        Self {
            window: Window::new(n),
            variance,
        }
    }
}

impl Indicator for Deviation {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.window.push(x);
        let value = self.window.full().then(|| {
            let v = self.window.variance();
            if self.variance { v } else { v.sqrt() }
        });
        set(out, 0, value);
    }
}

/// `zscore(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Zscore(Window);

impl Zscore {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }
}

impl Indicator for Zscore {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.0.push(x);
        let value = self
            .0
            .full()
            .then(|| ratio(x - self.0.mean(), self.0.variance().sqrt()))
            .flatten();
        set(out, 0, value);
    }
}

/// `bbands(x, n, mult)`: upper, middle, lower, width, percent_b.
#[derive(Clone, Debug)]
pub(crate) struct Bbands {
    window: Window,
    mult: f64,
}

impl Bbands {
    pub(crate) fn new(n: usize, mult: f64) -> Self {
        Self {
            window: Window::new(n),
            mult,
        }
    }
}

impl Indicator for Bbands {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..5).for_each(|i| set(out, i, None));
        let Some(x) = input.num(0) else { return };
        self.window.push(x);
        if !self.window.full() {
            return;
        }
        let middle = self.window.mean();
        let band = self.mult * self.window.variance().sqrt();
        let (upper, lower) = (middle + band, middle - band);
        set(out, 0, Some(upper));
        set(out, 1, Some(middle));
        set(out, 2, Some(lower));
        set(out, 3, ratio(upper - lower, middle));
        set(out, 4, ratio(x - lower, upper - lower));
    }
}

/// `keltner(series, n, mult, atr_n)`: upper, middle, lower.
#[derive(Clone, Debug)]
pub(crate) struct Keltner {
    middle: Smoother,
    atr: AtrCore,
    mult: f64,
}

impl Keltner {
    pub(crate) fn new(n: usize, mult: f64, atr_n: usize) -> Self {
        Self {
            middle: Smoother::ema(n),
            atr: AtrCore::new(atr_n),
            mult,
        }
    }
}

impl Indicator for Keltner {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..3).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        let middle = self.middle.update(bar.close);
        let atr = self.atr.update(bar);
        if let (Some(m), Some(a)) = (middle, atr) {
            set(out, 0, Some(m + self.mult * a));
            set(out, 1, Some(m));
            set(out, 2, Some(m - self.mult * a));
        }
    }
}

/// `donchian(series, n)`: upper, middle, lower.
#[derive(Clone, Debug)]
pub(crate) struct Donchian {
    highs: Window,
    lows: Window,
}

impl Donchian {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            highs: Window::new(n),
            lows: Window::new(n),
        }
    }
}

impl Indicator for Donchian {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..3).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        self.highs.push(bar.high);
        self.lows.push(bar.low);
        if self.highs.full() {
            let (upper, lower) = (self.highs.max(), self.lows.min());
            set(out, 0, Some(upper));
            set(out, 1, Some((upper + lower) / 2.0));
            set(out, 2, Some(lower));
        }
    }
}
