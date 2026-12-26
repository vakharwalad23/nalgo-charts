//! Bar replay and drawing history through the host.

use super::{ChartHost, ms};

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

    /// Takes back the last drawing change; false when there is none.
    pub fn undo(&mut self) -> bool {
        self.chart.undo()
    }

    /// Makes the last undone drawing change again; false when there is none.
    pub fn redo(&mut self) -> bool {
        self.chart.redo()
    }

    /// Keeps a copy of the selected drawing; false when none is selected.
    pub fn copy_drawing(&mut self) -> bool {
        self.chart.copy_drawing()
    }

    /// Adds the copied drawing again 5 bars later and selects it; false when nothing was copied.
    pub fn paste_drawing(&mut self) -> bool {
        self.chart.paste_drawing()
    }
}
