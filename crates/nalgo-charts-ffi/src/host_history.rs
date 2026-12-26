//! Drawing history through the host.

use super::ChartHost;

impl ChartHost {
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
