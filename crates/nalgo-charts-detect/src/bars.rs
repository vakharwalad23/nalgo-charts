//! Closed bars as the detector reads them, the recent ones it keeps and the average true range.

use std::collections::VecDeque;

use crate::settings::{ATR_BARS, BARS_KEPT, DENSE_SHARE, SESSION_BREAK_MS, VOLUME_BARS};

/// A closed bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Bar open time, Unix milliseconds.
    pub time: i64,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Volume, 0 when the instrument reports none.
    pub volume: f64,
}

/// A kept bar with its place on the bar axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kept {
    pub index: u64,
    pub bar: Bar,
}

/// The last `BARS_KEPT` bars, addressed by bar index.
#[derive(Clone, Debug, Default)]
pub(crate) struct Recent {
    bars: VecDeque<Kept>,
    // Shortest time between two bars so far, which is the bar length
    step: Option<i64>,
}

impl Recent {
    pub(crate) fn push(&mut self, index: u64, bar: Bar) {
        if let Some(last) = self.bars.back() {
            let apart = bar.time - last.bar.time;
            if apart > 0 {
                self.step = Some(self.step.map_or(apart, |step| step.min(apart)));
            }
        }
        if self.bars.len() == BARS_KEPT {
            self.bars.pop_front();
        }
        self.bars.push_back(Kept { index, bar });
    }

    /// The bar at `index`, when kept.
    pub(crate) fn at(&self, index: u64) -> Option<&Bar> {
        let first = self.bars.front()?.index;
        let offset = usize::try_from(index.checked_sub(first)?).ok()?;
        self.bars.get(offset).map(|k| &k.bar)
    }

    /// Kept bars from `from` to `to`, both included.
    pub(crate) fn span(&self, from: u64, to: u64) -> impl Iterator<Item = &Kept> {
        self.bars
            .iter()
            .filter(move |k| k.index >= from && k.index <= to)
    }

    /// Whether the bars from `from` to `to` have `DENSE_SHARE` of the bars their sessions could
    /// hold: a share that trades once in a few minutes leaves out the minutes between.
    pub(crate) fn dense(&self, from: u64, to: u64) -> bool {
        let Some(step) = self.step else {
            return true;
        };
        let (mut present, mut missing) = (0_i64, 0_i64);
        let mut last: Option<i64> = None;
        for kept in self.span(from, to) {
            present += 1;
            let apart = last.map_or(step, |time| kept.bar.time - time);
            if apart < SESSION_BREAK_MS {
                missing += (apart / step - 1).max(0);
            }
            last = Some(kept.bar.time);
        }
        present as f64 >= DENSE_SHARE * (present + missing) as f64
    }

    /// Whether every bar from `from` on is still kept.
    pub(crate) fn holds(&self, from: u64) -> bool {
        self.bars.front().is_some_and(|k| k.index <= from)
    }

    /// Average volume of the `VOLUME_BARS` bars before the newest; `None` without volume.
    pub(crate) fn volume_average(&self) -> Option<f64> {
        let n = self.bars.len().checked_sub(1)?.min(VOLUME_BARS);
        if n == 0 {
            return None;
        }
        let sum: f64 = self
            .bars
            .iter()
            .rev()
            .skip(1)
            .take(n)
            .map(|k| k.bar.volume)
            .sum();
        let average = sum / n as f64;
        (average > 0.0).then_some(average)
    }
}

/// Wilder's average true range.
#[derive(Clone, Debug, Default)]
pub(crate) struct Atr {
    prev_close: Option<f64>,
    seed: Vec<f64>,
    value: Option<f64>,
}

impl Atr {
    pub(crate) fn update(&mut self, bar: &Bar) -> Option<f64> {
        let range = match self.prev_close {
            Some(pc) => (bar.high - bar.low)
                .max((bar.high - pc).abs())
                .max((bar.low - pc).abs()),
            None => bar.high - bar.low,
        };
        self.prev_close = Some(bar.close);
        let n = ATR_BARS as f64;
        self.value = match self.value {
            Some(v) => Some((v * (n - 1.0) + range) / n),
            None => {
                self.seed.push(range);
                (self.seed.len() == ATR_BARS).then(|| {
                    let mean = self.seed.iter().sum::<f64>() / n;
                    self.seed = Vec::new();
                    mean
                })
            }
        };
        self.value.filter(|v| *v > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recent(times: impl IntoIterator<Item = i64>) -> Recent {
        let mut kept = Recent::default();
        for (index, time) in (0..).zip(times) {
            let bar = Bar {
                time,
                open: 100.0,
                high: 101.0,
                low: 99.0,
                close: 100.0,
                volume: 1.0,
            };
            kept.push(index, bar);
        }
        kept
    }

    #[test]
    fn bars_missing_inside_a_session_make_a_window_sparse() {
        assert!(recent((0..50).map(|i| i * 60_000)).dense(0, 49));
        // One minute in five without a trade still counts as dense, one in three does not
        let fifth = recent((0..100).filter(|i| i % 5 != 4).map(|i| i * 60_000));
        assert!(fifth.dense(0, 79));
        let third = recent((0..99).filter(|i| i % 3 != 2).map(|i| i * 60_000));
        assert!(!third.dense(0, 65));
        assert!(recent([]).dense(0, 0));
    }

    #[test]
    fn nights_and_weekends_are_no_missing_bars() {
        let day = 86_400_000;
        let sessions = (0..3).flat_map(|d| (0..20).map(move |i| d * day + i * 60_000));
        assert!(recent(sessions).dense(0, 59));
        let daily = (0..30).filter(|d| d % 7 < 5).map(|d| d * day);
        assert!(recent(daily).dense(0, 21));
    }
}
