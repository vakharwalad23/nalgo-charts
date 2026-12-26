//! Runs an indicator again from the first bar in small slices, so a page of older bars that lands
//! while the chart moves costs no frame. The rows already shown stay, against the bars they were
//! computed for, until the new run has caught up.

use super::engine::IndicatorRunner;
use super::indicator::Indicator;
use crate::bars::Bars;

/// A run from the first bar on its way beside the one shown.
#[derive(Debug)]
pub(super) struct Rebuild {
    runner: Box<dyn IndicatorRunner>,
    rows: Vec<f64>,
    pushed: usize,
}

impl Indicator {
    /// Starts a run over every bar after `added` older ones arrived in front of the bars it has;
    /// call `step_rebuild` until `rebuilding` answers no. An engine without a second runner runs
    /// them all at once.
    pub fn rebuild(&mut self, bars: &Bars, added: usize) {
        let Some(runner) = self.runner.again() else {
            self.run(bars);
            return;
        };
        self.first += added;
        self.fitted.set(None);
        self.next = Some(Rebuild {
            runner,
            rows: Vec::new(),
            pushed: 0,
        });
    }

    /// Whether a run is on its way.
    pub fn rebuilding(&self) -> bool {
        self.next.is_some()
    }

    /// Takes the run up to `budget` closed bars further and shows it once it has them all,
    /// answering how many it took.
    pub fn step_rebuild(&mut self, bars: &Bars, budget: usize) -> usize {
        let Some(next) = &mut self.next else {
            return 0;
        };
        let from = next.pushed;
        let to = bars.closed().min(from.saturating_add(budget));
        next.rows.reserve((to - from.min(to)) * self.width);
        for bar in bars.as_slice().get(from..to).unwrap_or_default() {
            next.runner.push_closed(bar, &mut next.rows);
            next.pushed += 1;
        }
        let taken = next.pushed - from;
        if next.pushed >= bars.closed()
            && let Some(done) = self.next.take()
        {
            self.runner = done.runner;
            self.rows = done.rows;
            self.pushed = done.pushed;
            self.first = 0;
            self.fitted.set(None);
            self.glide = None;
            self.sync(bars);
        }
        taken
    }
}

#[cfg(all(test, feature = "nsl"))]
mod tests {
    use super::*;
    use crate::bars::{Bar, TickEffect};
    use crate::indicators::NslEngine;

    const RIBBON: &str = include_str!("../../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");
    const MIN: i64 = 60_000;
    const OPEN: i64 = 1_792_122_300_000;

    fn bar(i: i64) -> Bar {
        let mid = 24_500.0 + (i as f64 * 0.13).sin() * 50.0;
        Bar {
            time: OPEN + i * MIN,
            open: mid,
            high: mid + 5.0,
            low: mid - 5.0,
            close: mid + 2.0,
            volume: 100.0,
        }
    }

    fn values(ind: &Indicator, bars: std::ops::Range<usize>) -> Vec<Option<f64>> {
        bars.map(|i| ind.plot_value(0, i)).collect()
    }

    #[test]
    fn a_sliced_run_keeps_the_shown_rows_then_matches_a_full_one() {
        let mut bars = Bars::new(MIN);
        bars.load((500..900).map(bar).collect(), true);
        let mut ind = Indicator::compile(&NslEngine, RIBBON, "1m", "").unwrap();
        ind.run(&bars);
        let shown = values(&ind, 0..400);
        assert_eq!(bars.prepend((0..500).map(bar).collect()), 500);
        ind.rebuild(&bars, 500);
        assert_eq!(ind.step_rebuild(&bars, 300), 300);
        assert!(ind.rebuilding());
        // The rows on screen stay with their own bars, and the older bars have none yet
        assert_eq!(values(&ind, 500..900), shown);
        assert!(ind.plot_value(0, 499).is_none() && ind.row(499).is_none());
        assert!(ind.value_range(600, 700).is_some() && ind.value_range(10, 20).is_none());
        // Bars go on opening meanwhile, for the shown run and the new one
        for k in 1..4 {
            let effect = bars.tick(OPEN + (899 + k) * MIN, 24_500.0, 1.0);
            assert_eq!(effect, TickEffect::Opened);
            ind.sync(&bars);
            assert!(ind.plot_value(0, bars.len() - 1).is_some());
        }
        let mut calls = 0;
        while ind.rebuilding() {
            ind.step_rebuild(&bars, 300);
            calls += 1;
        }
        assert_eq!(calls, 3);
        let mut full = Indicator::compile(&NslEngine, RIBBON, "1m", "").unwrap();
        full.run(&bars);
        let all = 0..bars.len();
        assert_eq!(values(&ind, all.clone()), values(&full, all));
    }
}
