//! The chart's indicators: adding them, keeping them in step with the bars, and running them again
//! a slice per frame while the chart moves.

use nalgo_charts_time::Zone;

use super::Chart;
use crate::indicators::{Indicator, IndicatorError};

/// Bars run again within one frame, over all indicators: about 2 ms in a browser. A chart of
/// no more bars than this runs at once.
const SLICE_BARS: usize = 400;

impl Chart {
    /// Sets the trading sessions indicators read (session VWAP, daily levels).
    pub fn set_sessions(&mut self, sessions: &[(i64, i64)]) {
        // Every page of history sends the table again, mostly unchanged
        if self.sessions == sessions {
            return;
        }
        self.touch_view();
        self.sessions = sessions.to_vec();
        self.pass_sessions();
    }

    /// Sets the clock that labels under a day show and the exchange's own, which dates longer
    /// bars and sessions; a bar of a day or longer is stamped with a moment inside its trading
    /// day there. Both are UTC until set.
    pub fn set_zones(&mut self, shown: Zone, exchange: Zone) {
        if self.zone == shown && self.exchange == exchange {
            return;
        }
        self.touch_view();
        self.zone = shown;
        if self.exchange != exchange {
            self.bars.set_calendar(&self.timeframe, &exchange);
            if let Some(renko) = &mut self.renko {
                renko.source.set_calendar(&self.timeframe, &exchange);
            }
            self.exchange = exchange;
            self.pass_sessions();
        }
    }

    /// The clock the labels show and the exchange's own.
    pub fn zones(&self) -> (&Zone, &Zone) {
        (&self.zone, &self.exchange)
    }

    fn pass_sessions(&mut self) {
        for indicator in self.indicators.values_mut() {
            indicator.set_sessions(&self.sessions, &self.exchange);
        }
        self.refresh_indicators(0);
    }

    /// Adds or replaces an indicator by id, with its input values as a JSON object or empty, and
    /// runs it over the bars.
    pub fn set_indicator(
        &mut self,
        id: &str,
        text: &str,
        inputs: &str,
    ) -> Result<(), IndicatorError> {
        self.touch();
        let mut indicator =
            Indicator::compile(self.engine.as_ref(), text, &self.timeframe, inputs)?;
        if !self.sessions.is_empty() || self.exchange != Zone::UTC {
            indicator.set_sessions(&self.sessions, &self.exchange);
        }
        indicator.run(&self.bars);
        self.indicators.insert(id, indicator);
        Ok(())
    }

    /// Removes an indicator.
    pub fn remove_indicator(&mut self, id: &str) -> bool {
        self.touch();
        self.motion.panes.remove(id);
        self.indicators.remove(id).is_some()
    }

    /// An indicator by id, to show or hide it or set its colors.
    pub fn indicator_mut(&mut self, id: &str) -> Option<&mut Indicator> {
        self.touch();
        self.indicators.get_mut(id)
    }

    /// Indicators by id.
    pub fn indicators(&self) -> impl Iterator<Item = (&str, &Indicator)> {
        self.indicators.iter()
    }

    pub(super) fn rerun(&mut self) {
        for indicator in self.indicators.values_mut() {
            indicator.run(&self.bars);
        }
        self.scan_patterns();
        self.place();
    }

    pub(super) fn sync_indicators(&mut self) {
        for indicator in self.indicators.values_mut() {
            indicator.sync(&self.bars);
        }
        self.sync_patterns();
    }

    /// Runs the indicators again after `added` older bars arrived or the sessions changed. A long
    /// chart that steps its frames spreads the work over them, so nothing on screen halts.
    pub(super) fn refresh_indicators(&mut self, added: usize) {
        let sliced = self.motion.on() && self.replay.is_none() && self.bars.len() > SLICE_BARS;
        for indicator in self.indicators.values_mut() {
            if sliced {
                indicator.rebuild(&self.bars, added);
            } else {
                indicator.run(&self.bars);
            }
        }
    }

    /// Takes the runs under way one slice further, answering whether one was finished and shown
    /// and whether any is left.
    pub(super) fn step_indicators(&mut self) -> (bool, bool) {
        let mut budget = SLICE_BARS;
        let (mut shown, mut left) = (false, false);
        for indicator in self.indicators.values_mut() {
            if !indicator.rebuilding() {
                continue;
            }
            if budget > 0 {
                budget -= indicator.step_rebuild(&self.bars, budget).min(budget);
                shown |= !indicator.rebuilding();
            }
            left |= indicator.rebuilding();
        }
        if shown {
            self.touch_view();
        }
        (shown, left)
    }

    /// Finishes the runs under way at once, for a host that stops stepping frames.
    pub(super) fn finish_indicators(&mut self) {
        for indicator in self.indicators.values_mut() {
            if indicator.rebuilding() {
                indicator.run(&self.bars);
            }
        }
    }
}
