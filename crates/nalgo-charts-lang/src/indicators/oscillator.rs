//! Oscillators.

use super::window::{Sma, Smoother, Window, ratio};
use super::{Indicator, Input, set};
use crate::ir::Value;

/// Wilder RSI from average gains and losses.
#[derive(Clone, Debug)]
pub(crate) struct RsiCore {
    prev: Option<f64>,
    gain: Smoother,
    loss: Smoother,
}

impl RsiCore {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            prev: None,
            gain: Smoother::wilder(n),
            loss: Smoother::wilder(n),
        }
    }

    pub(crate) fn update(&mut self, x: f64) -> Option<f64> {
        let prev = self.prev.replace(x)?;
        let change = x - prev;
        let gain = self.gain.update(change.max(0.0));
        let loss = self.loss.update((-change).max(0.0));
        let (gain, loss) = gain.zip(loss)?;
        Some(match (gain == 0.0, loss == 0.0) {
            (true, true) => 50.0,
            (_, true) => 100.0,
            _ => 100.0 - 100.0 / (1.0 + gain / loss),
        })
    }
}

/// `rsi(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Rsi(RsiCore);

impl Rsi {
    pub(crate) fn new(n: usize) -> Self {
        Self(RsiCore::new(n))
    }
}

impl Indicator for Rsi {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let value = input.num(0).and_then(|x| self.0.update(x));
        set(out, 0, value);
    }
}

/// `macd(x, fast, slow, signal)`: line, signal, hist.
#[derive(Clone, Debug)]
pub(crate) struct Macd {
    fast: Smoother,
    slow: Smoother,
    signal: Smoother,
}

impl Macd {
    pub(crate) fn new(fast: usize, slow: usize, signal: usize) -> Self {
        Self {
            fast: Smoother::ema(fast),
            slow: Smoother::ema(slow),
            signal: Smoother::ema(signal),
        }
    }
}

impl Indicator for Macd {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            (0..3).for_each(|i| set(out, i, None));
            return;
        };
        let line = match (self.fast.update(x), self.slow.update(x)) {
            (Some(f), Some(s)) => Some(f - s),
            _ => None,
        };
        let signal = line.and_then(|l| self.signal.update(l));
        set(out, 0, line);
        set(out, 1, signal);
        set(out, 2, line.zip(signal).map(|(l, s)| l - s));
    }
}

/// Stochastic of a value against its own range, smoothed: shared by `stoch` and `stoch_rsi`.
#[derive(Clone, Debug)]
struct StochCore {
    highs: Window,
    lows: Window,
    k: Sma,
    d: Sma,
}

impl StochCore {
    fn new(n: usize, k: usize, d: usize) -> Self {
        Self {
            highs: Window::new(n),
            lows: Window::new(n),
            k: Sma::new(k),
            d: Sma::new(d),
        }
    }

    fn update(&mut self, high: f64, low: f64, x: f64, out: &mut [Value]) {
        self.highs.push(high);
        self.lows.push(low);
        let raw = if self.highs.full() {
            let (hh, ll) = (self.highs.max(), self.lows.min());
            ratio(x - ll, hh - ll).map(|r| 100.0 * r)
        } else {
            None
        };
        let k = raw.and_then(|r| self.k.update(r));
        let d = k.and_then(|k| self.d.update(k));
        set(out, 0, k);
        set(out, 1, d);
    }
}

/// `stoch(series, k, d, smooth)`.
#[derive(Clone, Debug)]
pub(crate) struct Stoch(StochCore);

impl Stoch {
    pub(crate) fn new(k: usize, d: usize, smooth: usize) -> Self {
        Self(StochCore::new(k, smooth, d))
    }
}

impl Indicator for Stoch {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        match input.bar {
            Some(bar) => self.0.update(bar.high, bar.low, bar.close, out),
            None => (0..2).for_each(|i| set(out, i, None)),
        }
    }
}

/// `stoch_rsi(x, rsi_n, n, k, d)`.
#[derive(Clone, Debug)]
pub(crate) struct StochRsi {
    rsi: RsiCore,
    stoch: StochCore,
}

impl StochRsi {
    pub(crate) fn new(rsi_n: usize, n: usize, k: usize, d: usize) -> Self {
        Self {
            rsi: RsiCore::new(rsi_n),
            stoch: StochCore::new(n, k, d),
        }
    }
}

impl Indicator for StochRsi {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        match input.num(0).and_then(|x| self.rsi.update(x)) {
            Some(r) => self.stoch.update(r, r, r, out),
            None => (0..2).for_each(|i| set(out, i, None)),
        }
    }
}

/// `cci(series, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Cci(Window);

impl Cci {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }
}

impl Indicator for Cci {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        let tp = bar.typical();
        self.0.push(tp);
        let value = self.0.full().then(|| {
            let mean = self.0.mean();
            let deviation =
                self.0.iter().map(|x| (x - mean).abs()).sum::<f64>() / self.0.len() as f64;
            ratio(tp - mean, 0.015 * deviation)
        });
        set(out, 0, value.flatten());
    }
}

/// `willr(series, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Willr {
    highs: Window,
    lows: Window,
}

impl Willr {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            highs: Window::new(n),
            lows: Window::new(n),
        }
    }
}

impl Indicator for Willr {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        self.highs.push(bar.high);
        self.lows.push(bar.low);
        let value = self.highs.full().then(|| {
            let (hh, ll) = (self.highs.max(), self.lows.min());
            ratio(hh - bar.close, hh - ll).map(|r| -100.0 * r)
        });
        set(out, 0, value.flatten());
    }
}

/// `mfi(series, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Mfi {
    prev: Option<f64>,
    positive: Window,
    negative: Window,
}

impl Mfi {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            prev: None,
            positive: Window::new(n),
            negative: Window::new(n),
        }
    }
}

impl Indicator for Mfi {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        let tp = bar.typical();
        let Some(prev) = self.prev.replace(tp) else {
            set(out, 0, None);
            return;
        };
        let flow = tp * bar.volume;
        self.positive.push(if tp > prev { flow } else { 0.0 });
        self.negative.push(if tp < prev { flow } else { 0.0 });
        let value = self.positive.full().then(|| {
            let (p, n) = (self.positive.sum(), self.negative.sum());
            match (p == 0.0, n == 0.0) {
                (true, true) => 50.0,
                (_, true) => 100.0,
                _ => 100.0 - 100.0 / (1.0 + p / n),
            }
        });
        set(out, 0, value);
    }
}

/// `adx(series, n)`: adx, plus_di, minus_di with Wilder smoothing.
#[derive(Clone, Debug)]
pub(crate) struct Adx {
    prev: Option<(f64, f64, f64)>,
    tr: Smoother,
    plus: Smoother,
    minus: Smoother,
    adx: Smoother,
}

impl Adx {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            prev: None,
            tr: Smoother::wilder(n),
            plus: Smoother::wilder(n),
            minus: Smoother::wilder(n),
            adx: Smoother::wilder(n),
        }
    }
}

impl Indicator for Adx {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..3).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        let Some((ph, pl, pc)) = self.prev.replace((bar.high, bar.low, bar.close)) else {
            return;
        };
        let up = bar.high - ph;
        let down = pl - bar.low;
        let plus_dm = if up > down && up > 0.0 { up } else { 0.0 };
        let minus_dm = if down > up && down > 0.0 { down } else { 0.0 };
        let tr = (bar.high - bar.low)
            .max((bar.high - pc).abs())
            .max((bar.low - pc).abs());
        let (Some(tr), Some(p), Some(m)) = (
            self.tr.update(tr),
            self.plus.update(plus_dm),
            self.minus.update(minus_dm),
        ) else {
            return;
        };
        let plus_di = ratio(100.0 * p, tr).unwrap_or(0.0);
        let minus_di = ratio(100.0 * m, tr).unwrap_or(0.0);
        let dx = ratio(100.0 * (plus_di - minus_di).abs(), plus_di + minus_di).unwrap_or(0.0);
        set(out, 0, self.adx.update(dx));
        set(out, 1, Some(plus_di));
        set(out, 2, Some(minus_di));
    }
}

/// `aroon(series, n)`: up, down, oscillator.
#[derive(Clone, Debug)]
pub(crate) struct Aroon {
    n: usize,
    highs: Window,
    lows: Window,
}

impl Aroon {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            n: n.max(1),
            highs: Window::new(n + 1),
            lows: Window::new(n + 1),
        }
    }
}

impl Indicator for Aroon {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..3).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        self.highs.push(bar.high);
        self.lows.push(bar.low);
        if !self.highs.full() {
            return;
        }
        let n = self.n as f64;
        let up = 100.0 * (n - self.highs.since_max() as f64) / n;
        let down = 100.0 * (n - self.lows.since_min() as f64) / n;
        set(out, 0, Some(up));
        set(out, 1, Some(down));
        set(out, 2, Some(up - down));
    }
}
