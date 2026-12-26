//! Moving averages.

use super::window::{Sma, Smoother, Window, Wma, ratio};
use super::{Indicator, Input, set};
use crate::ir::Value;

/// `sma(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct SmaNode(Sma);

impl SmaNode {
    pub(crate) fn new(n: usize) -> Self {
        Self(Sma::new(n))
    }
}

impl Indicator for SmaNode {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let value = input.num(0).and_then(|x| self.0.update(x));
        set(out, 0, value);
    }
}

/// `wma(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct WmaNode(Wma);

impl WmaNode {
    pub(crate) fn new(n: usize) -> Self {
        Self(Wma::new(n))
    }
}

impl Indicator for WmaNode {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let value = input.num(0).and_then(|x| self.0.update(x));
        set(out, 0, value);
    }
}

/// `ema`, `rma`, `dema` and `tema`: one to three nested smoothers.
#[derive(Clone, Debug)]
pub(crate) struct Nested {
    stages: Vec<Smoother>,
}

impl Nested {
    pub(crate) fn new(n: usize, depth: usize, ema: bool) -> Self {
        let make = || {
            if ema {
                Smoother::ema(n)
            } else {
                Smoother::wilder(n)
            }
        };
        Self {
            stages: (0..depth).map(|_| make()).collect(),
        }
    }
}

impl Indicator for Nested {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(mut x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        let mut values = [None; 3];
        for (i, stage) in self.stages.iter_mut().enumerate() {
            match stage.update(x) {
                Some(v) => {
                    values[i] = Some(v);
                    x = v;
                }
                None => break,
            }
        }
        let value = match (self.stages.len(), values) {
            (1, [Some(e1), ..]) => Some(e1),
            (2, [Some(e1), Some(e2), _]) => Some(2.0 * e1 - e2),
            (3, [Some(e1), Some(e2), Some(e3)]) => Some(3.0 * e1 - 3.0 * e2 + e3),
            _ => None,
        };
        set(out, 0, value);
    }
}

/// `hma(x, n)`: wma(2 * wma(x, n / 2) - wma(x, n), sqrt(n)).
#[derive(Clone, Debug)]
pub(crate) struct Hma {
    half: Wma,
    full: Wma,
    outer: Wma,
}

impl Hma {
    pub(crate) fn new(n: usize) -> Self {
        let root = (n as f64).sqrt().floor() as usize;
        Self {
            half: Wma::new((n / 2).max(1)),
            full: Wma::new(n),
            outer: Wma::new(root.max(1)),
        }
    }
}

impl Indicator for Hma {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        let half = self.half.update(x);
        let full = self.full.update(x);
        let value = match (half, full) {
            (Some(h), Some(f)) => self.outer.update(2.0 * h - f),
            _ => None,
        };
        set(out, 0, value);
    }
}

/// `vwma(series, n)`: volume weighted average of the close.
#[derive(Clone, Debug)]
pub(crate) struct Vwma {
    weighted: Window,
    volume: Window,
}

impl Vwma {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            weighted: Window::new(n),
            volume: Window::new(n),
        }
    }
}

impl Indicator for Vwma {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set(out, 0, None);
            return;
        };
        self.weighted.push(bar.close * bar.volume);
        self.volume.push(bar.volume);
        let value = self
            .volume
            .full()
            .then(|| ratio(self.weighted.sum(), self.volume.sum()))
            .flatten();
        set(out, 0, value);
    }
}
