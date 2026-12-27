//! The chart pattern overlay through the host: which patterns show, and the one selected.

use nalgo_charts::chart::Event;
use nalgo_charts::patterns::{PatternEvent, PatternPick, PatternsChart, Scale};

use super::ChartHost;
use crate::abi::with;

impl ChartHost {
    /// Shows the chart patterns of the scales whose bits are set (1 small, 2 medium, 4 large)
    /// with at least `min_quality`; no bit hides them.
    pub fn set_patterns(&mut self, scales: u32, min_quality: u32) {
        let scales: Vec<Scale> = Scale::ALL
            .into_iter()
            .enumerate()
            .filter(|(i, _)| scales & (1 << i) != 0)
            .map(|(_, s)| s)
            .collect();
        self.chart
            .set_patterns(&scales, u8::try_from(min_quality).unwrap_or(u8::MAX));
    }

    /// Selects a pattern by id and brings it on screen, queueing its event; false when it is
    /// not on the loaded bars.
    pub fn focus_pattern(&mut self, id: f64) -> bool {
        // Ids are 52 bits, so an f64 holds each exactly
        if !(0.0..9_007_199_254_740_992.0).contains(&id) || id.fract() != 0.0 {
            return false;
        }
        let found = self.chart.focus_pattern(id as u64);
        if found {
            self.queue_pattern(self.chart.selected_pattern());
        }
        found
    }

    /// Lets go of the selected pattern; false when none was.
    pub fn clear_pattern(&mut self) -> bool {
        self.chart.clear_pattern()
    }

    /// Adds the selected pattern's lines as drawings; true when the drawings changed.
    #[cfg(feature = "drawings")]
    pub fn copy_pattern(&mut self) -> bool {
        use nalgo_charts::drawings::DrawingsChart;

        let lines = self.chart.pattern_lines();
        self.chart.add_lines(&lines)
    }

    /// Queues the selected pattern when a closed bar moved it; true when it did.
    pub(super) fn queue_pattern_change(&mut self) -> bool {
        let Some(change) = self.chart.take_pattern_change() else {
            return false;
        };
        self.queue_pattern(change);
        true
    }

    fn queue_pattern(&mut self, pick: Option<PatternPick>) {
        let event = PatternEvent::Selected(pick);
        self.queue(event.code(), &event.data());
    }
}

/// Shows the chart patterns of the scales whose bits are set (1 small, 2 medium, 4 large) with
/// at least `min_quality` (1 to 10); no bit hides them.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_patterns(handle: *mut ChartHost, scales: u32, min_quality: u32) {
    with(handle, (), |h| h.set_patterns(scales, min_quality));
}

/// Selects the pattern `id` and brings it on screen, with its event queued; 1 when it is on the
/// loaded bars.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_focus_pattern(handle: *mut ChartHost, id: f64) -> u32 {
    with(handle, 0, |h| u32::from(h.focus_pattern(id)))
}

/// Lets go of the selected pattern; 1 when one was.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_clear_pattern(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.clear_pattern()))
}

/// Adds the selected pattern's lines as trend lines; 1 when the drawings changed.
#[cfg(feature = "drawings")]
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_copy_pattern(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.copy_pattern()))
}

#[cfg(test)]
#[path = "host_patterns_tests.rs"]
mod tests;
