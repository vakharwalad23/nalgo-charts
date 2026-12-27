//! Building blocks shared by the indicators: fixed windows, smoothers and weighted averages.

use std::collections::VecDeque;

/// The last `cap` values, newest at the back, with a running sum that is recomputed every `cap`
/// pushes so rounding error cannot build up over a long run.
#[derive(Clone, Debug)]
pub(crate) struct Window {
    values: VecDeque<f64>,
    cap: usize,
    sum: f64,
    since_exact: usize,
}

impl Window {
    pub(crate) fn new(cap: usize) -> Self {
        let cap = cap.max(1);
        Self {
            values: VecDeque::with_capacity(cap + 1),
            cap,
            sum: 0.0,
            since_exact: 0,
        }
    }

    pub(crate) fn push(&mut self, x: f64) {
        self.values.push_back(x);
        self.sum += x;
        if self.values.len() > self.cap
            && let Some(old) = self.values.pop_front()
        {
            self.sum -= old;
        }
        self.since_exact += 1;
        if self.since_exact >= self.cap {
            self.sum = self.values.iter().sum();
            self.since_exact = 0;
        }
    }

    pub(crate) fn full(&self) -> bool {
        self.values.len() == self.cap
    }

    pub(crate) fn len(&self) -> usize {
        self.values.len()
    }

    pub(crate) fn sum(&self) -> f64 {
        self.sum
    }

    pub(crate) fn mean(&self) -> f64 {
        self.sum / self.values.len().max(1) as f64
    }

    /// Value `back` pushes ago (0 is the newest).
    pub(crate) fn ago(&self, back: usize) -> Option<f64> {
        let len = self.values.len();
        if back >= len {
            return None;
        }
        self.values.get(len - 1 - back).copied()
    }

    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = f64> + ExactSizeIterator + '_ {
        self.values.iter().copied()
    }

    pub(crate) fn max(&self) -> f64 {
        self.iter().fold(f64::NEG_INFINITY, f64::max)
    }

    pub(crate) fn min(&self) -> f64 {
        self.iter().fold(f64::INFINITY, f64::min)
    }

    /// Population variance.
    pub(crate) fn variance(&self) -> f64 {
        let mean = self.mean();
        let n = self.values.len().max(1) as f64;
        self.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n
    }

    /// Weighted average with weights 1 (oldest) to n (newest).
    pub(crate) fn weighted(&self) -> f64 {
        let n = self.values.len();
        let total = (n * (n + 1) / 2) as f64;
        self.iter()
            .enumerate()
            .map(|(i, x)| x * (i + 1) as f64)
            .sum::<f64>()
            / total
    }

    /// Least squares line through the window: (value at the newest point, slope per push).
    pub(crate) fn regression(&self) -> (f64, f64) {
        let n = self.values.len() as f64;
        let (mut sx, mut sy, mut sxy, mut sxx) = (0.0, 0.0, 0.0, 0.0);
        for (i, y) in self.iter().enumerate() {
            let x = i as f64;
            sx += x;
            sy += y;
            sxy += x * y;
            sxx += x * x;
        }
        let denominator = n * sxx - sx * sx;
        let slope = if denominator == 0.0 {
            0.0
        } else {
            (n * sxy - sx * sy) / denominator
        };
        let intercept = (sy - slope * sx) / n;
        (intercept + slope * (n - 1.0), slope)
    }

    /// Pushes since the newest maximum (0 when it is the newest value).
    pub(crate) fn since_max(&self) -> usize {
        let mut best = (f64::NEG_INFINITY, 0);
        for (back, x) in self.iter().rev().enumerate() {
            if x > best.0 {
                best = (x, back);
            }
        }
        best.1
    }

    /// Pushes since the newest minimum.
    pub(crate) fn since_min(&self) -> usize {
        let mut best = (f64::INFINITY, 0);
        for (back, x) in self.iter().rev().enumerate() {
            if x < best.0 {
                best = (x, back);
            }
        }
        best.1
    }
}

/// Exponential smoothing seeded with the simple average of the first `n` values.
#[derive(Clone, Debug)]
pub(crate) struct Smoother {
    n: usize,
    alpha: f64,
    seed_sum: f64,
    count: usize,
    value: Option<f64>,
}

impl Smoother {
    /// The EMA weighting, 2 / (n + 1).
    pub(crate) fn ema(n: usize) -> Self {
        Self::with_alpha(n, 2.0 / (n.max(1) as f64 + 1.0))
    }

    /// Wilder's weighting, 1 / n.
    pub(crate) fn wilder(n: usize) -> Self {
        Self::with_alpha(n, 1.0 / n.max(1) as f64)
    }

    fn with_alpha(n: usize, alpha: f64) -> Self {
        Self {
            n: n.max(1),
            alpha,
            seed_sum: 0.0,
            count: 0,
            value: None,
        }
    }

    pub(crate) fn update(&mut self, x: f64) -> Option<f64> {
        match self.value {
            Some(v) => self.value = Some(v + self.alpha * (x - v)),
            None => {
                self.seed_sum += x;
                self.count += 1;
                if self.count == self.n {
                    self.value = Some(self.seed_sum / self.n as f64);
                }
            }
        }
        self.value
    }
}

/// Simple moving average.
#[derive(Clone, Debug)]
pub(crate) struct Sma(Window);

impl Sma {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }

    pub(crate) fn update(&mut self, x: f64) -> Option<f64> {
        self.0.push(x);
        self.0.full().then(|| self.0.mean())
    }
}

/// Weighted moving average.
#[derive(Clone, Debug)]
pub(crate) struct Wma(Window);

impl Wma {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }

    pub(crate) fn update(&mut self, x: f64) -> Option<f64> {
        self.0.push(x);
        self.0.full().then(|| self.0.weighted())
    }
}

/// `a / b`, or `None` when `b` is zero or the result is not finite.
pub(crate) fn ratio(a: f64, b: f64) -> Option<f64> {
    let r = a / b;
    (b != 0.0 && r.is_finite()).then_some(r)
}
