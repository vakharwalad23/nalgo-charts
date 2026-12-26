//! The last bars a candle pattern reads, newest first, in a fixed ring with no allocation per bar.

use crate::indicators::Bar;

/// Bars kept: the longest pattern (four candles) plus the ten-bar averages behind it.
pub(crate) const CAPACITY: usize = 16;

/// A ring of the most recent bars.
#[derive(Clone, Debug)]
pub(crate) struct Window {
    bars: [Option<Bar>; CAPACITY],
    head: usize,
    len: usize,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            bars: [None; CAPACITY],
            head: 0,
            len: 0,
        }
    }
}

impl Window {
    /// Adds the newest bar, dropping the oldest when full.
    pub(crate) fn push(&mut self, bar: Bar) {
        self.head = (self.head + 1) % CAPACITY;
        if let Some(slot) = self.bars.get_mut(self.head) {
            *slot = Some(bar);
        }
        self.len = (self.len + 1).min(CAPACITY);
    }

    /// Bars held.
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    /// The bar `back` bars before the newest (0 is the newest).
    pub(crate) fn at(&self, back: usize) -> Option<&Bar> {
        if back >= self.len {
            return None;
        }
        let index = (self.head + CAPACITY - back) % CAPACITY;
        self.bars.get(index).and_then(Option::as_ref)
    }
}
