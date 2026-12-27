//! Bar replay through the host.

use nalgo_charts::replay::ReplayChart;

use super::{ChartHost, ms};
use crate::abi::with;

impl ChartHost {
    /// Starts replay at the last bar opened at or before `at_ms`; false without bars or time.
    pub fn start_replay(&mut self, at_ms: f64) -> bool {
        ms(at_ms).is_some_and(|at| self.chart.start_replay(at))
    }

    /// Shows the next bar; false when not replaying.
    pub fn replay_step(&mut self) -> bool {
        self.chart.replay_step()
    }

    /// Hides the newest shown bar; false when not replaying or one bar is left.
    pub fn replay_back(&mut self) -> bool {
        self.chart.replay_back()
    }

    /// Ends replay; false when not replaying.
    pub fn stop_replay(&mut self) -> bool {
        self.chart.stop_replay()
    }

    /// Turns pick mode on or off.
    pub fn set_replay_pick(&mut self, on: bool) {
        self.chart.set_replay_pick(on);
    }

    /// Bars shown while replaying, 0 when not replaying.
    pub fn replay_shown(&self) -> u32 {
        self.chart
            .replay()
            .map_or(0, |(shown, _)| u32::try_from(shown).unwrap_or(u32::MAX))
    }
}

/// Starts replay at the last bar opened at or before `at_ms`; 1 when started.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_start_replay(handle: *mut ChartHost, at_ms: f64) -> u32 {
    with(handle, 0, |h| u32::from(h.start_replay(at_ms)))
}

/// Shows the next replay bar; stepping onto the last bar ends replay. 1 when it changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_step(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.replay_step()))
}

/// Hides the newest replay bar; 1 when it changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_back(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.replay_back()))
}

/// Ends replay; 1 when it was replaying.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_stop_replay(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.stop_replay()))
}

/// Turns replay pick mode on (1) or off (0): the next press starts replay at its bar.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_replay_pick(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_replay_pick(on != 0));
}

/// Bars shown while replaying, 0 when not replaying.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_shown(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.replay_shown())
}
