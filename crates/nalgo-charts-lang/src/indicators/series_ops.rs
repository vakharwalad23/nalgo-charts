//! Operations on a value's history: crossings, extremes, counts, changes and `x[n]`.

use std::collections::VecDeque;

use super::window::{Window, ratio};
use super::{Indicator, Input, set, set_bool};
use crate::catalog::Func;
use crate::ir::Value;

/// `x[n]` of a computed value: its value `n` updates ago.
#[derive(Clone, Debug)]
pub(crate) struct History {
    n: usize,
    values: VecDeque<Value>,
}

impl History {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            n,
            values: VecDeque::with_capacity(n + 2),
        }
    }
}

impl Indicator for History {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        self.values
            .push_back(input.values.first().cloned().unwrap_or(Value::Na));
        if self.values.len() > self.n + 1 {
            self.values.pop_front();
        }
        if let Some(slot) = out.get_mut(0) {
            *slot = if self.values.len() == self.n + 1 {
                self.values.front().cloned().unwrap_or(Value::Na)
            } else {
                Value::Na
            };
        }
    }
}

/// How `change` compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChangeKind {
    /// x - x[n].
    Difference,
    /// (x - x[n]) / x[n].
    Ratio,
}

/// `change`, `change_pct`, `mom` and `roc`.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    window: Window,
    n: usize,
    kind: ChangeKind,
}

impl Change {
    pub(crate) fn new(n: usize, kind: ChangeKind) -> Self {
        Self {
            window: Window::new(n + 1),
            n,
            kind,
        }
    }
}

impl Indicator for Change {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.window.push(x);
        let value = self.window.ago(self.n).and_then(|old| match self.kind {
            ChangeKind::Difference => Some(x - old),
            ChangeKind::Ratio => ratio(x - old, old),
        });
        set(out, 0, value);
    }
}

/// `crosses_above`, `crosses_below` and `crosses`.
#[derive(Clone, Debug)]
pub(crate) struct Cross {
    func: Func,
    prev: Option<(f64, f64)>,
}

impl Cross {
    pub(crate) fn new(func: Func) -> Self {
        Self { func, prev: None }
    }
}

impl Indicator for Cross {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let now = input.num(0).zip(input.num(1));
        let value = match (self.prev, now) {
            (Some((pa, pb)), Some((a, b))) => {
                let above = pa <= pb && a > b;
                let below = pa >= pb && a < b;
                Some(match self.func {
                    Func::CrossesAbove => above,
                    Func::CrossesBelow => below,
                    _ => above || below,
                })
            }
            _ => None,
        };
        self.prev = now;
        set_bool(out, 0, value);
    }
}

/// `rising(x, n)` and `falling(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Monotone {
    window: Window,
    up: bool,
}

impl Monotone {
    pub(crate) fn new(n: usize, up: bool) -> Self {
        Self {
            window: Window::new(n + 1),
            up,
        }
    }
}

impl Indicator for Monotone {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set_bool(out, 0, None);
            return;
        };
        self.window.push(x);
        let value = self.window.full().then(|| {
            let values: Vec<f64> = self.window.iter().collect();
            values
                .windows(2)
                .all(|w| if self.up { w[1] > w[0] } else { w[1] < w[0] })
        });
        set_bool(out, 0, value);
    }
}

/// `highest(x, n)` and `lowest(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Extreme {
    window: Window,
    high: bool,
}

impl Extreme {
    pub(crate) fn new(n: usize, high: bool) -> Self {
        Self {
            window: Window::new(n),
            high,
        }
    }
}

impl Indicator for Extreme {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.window.push(x);
        let value = self.window.full().then(|| {
            if self.high {
                self.window.max()
            } else {
                self.window.min()
            }
        });
        set(out, 0, value);
    }
}

/// `bars_since(condition)`.
#[derive(Clone, Debug, Default)]
pub(crate) struct BarsSince(Option<usize>);

impl Indicator for BarsSince {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        self.0 = if input.flag(0) {
            Some(0)
        } else {
            self.0.map(|n| n + 1)
        };
        set(out, 0, self.0.map(|n| n as f64));
    }
}

/// `count(condition, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Count(Window);

impl Count {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }
}

impl Indicator for Count {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        self.0.push(if input.flag(0) { 1.0 } else { 0.0 });
        set(out, 0, self.0.full().then(|| self.0.sum().round()));
    }
}

/// `sum(x, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Sum(Window);

impl Sum {
    pub(crate) fn new(n: usize) -> Self {
        Self(Window::new(n))
    }
}

impl Indicator for Sum {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(x) = input.num(0) else {
            set(out, 0, None);
            return;
        };
        self.0.push(x);
        set(out, 0, self.0.full().then(|| self.0.sum()));
    }
}

/// `value_when(condition, x, k)`.
#[derive(Clone, Debug)]
pub(crate) struct ValueWhen {
    k: usize,
    values: VecDeque<Option<f64>>,
}

impl ValueWhen {
    pub(crate) fn new(k: usize) -> Self {
        Self {
            k,
            values: VecDeque::with_capacity(k + 2),
        }
    }
}

impl Indicator for ValueWhen {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        if input.flag(0) {
            self.values.push_back(input.num(1));
            if self.values.len() > self.k + 1 {
                self.values.pop_front();
            }
        }
        let value = (self.values.len() == self.k + 1)
            .then(|| self.values.front().copied().flatten())
            .flatten();
        set(out, 0, value);
    }
}

/// `cum(x)`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cum(Option<f64>);

impl Indicator for Cum {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        if let Some(x) = input.num(0) {
            self.0 = Some(self.0.unwrap_or(0.0) + x);
        }
        set(out, 0, self.0);
    }
}

/// `correlation(a, b, n)`.
#[derive(Clone, Debug)]
pub(crate) struct Correlation {
    a: Window,
    b: Window,
}

impl Correlation {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            a: Window::new(n),
            b: Window::new(n),
        }
    }
}

impl Indicator for Correlation {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some((a, b)) = input.num(0).zip(input.num(1)) else {
            set(out, 0, None);
            return;
        };
        self.a.push(a);
        self.b.push(b);
        if !self.a.full() {
            set(out, 0, None);
            return;
        }
        let (ma, mb) = (self.a.mean(), self.b.mean());
        let (mut cov, mut va, mut vb) = (0.0, 0.0, 0.0);
        for (x, y) in self.a.iter().zip(self.b.iter()) {
            cov += (x - ma) * (y - mb);
            va += (x - ma) * (x - ma);
            vb += (y - mb) * (y - mb);
        }
        set(out, 0, ratio(cov, (va * vb).sqrt()));
    }
}

/// A function that is not stateful; never built for a valid program.
#[derive(Clone, Debug)]
pub(crate) struct Unsupported;

impl Indicator for Unsupported {
    fn update(&mut self, _input: &Input<'_>, out: &mut [Value]) {
        out.iter_mut().for_each(|v| *v = Value::Na);
    }
}
