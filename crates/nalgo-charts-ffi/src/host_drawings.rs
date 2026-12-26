//! Drawings through the host: the saved ones, the tool in use, changes and their history.

use nalgo_charts::drawings::{DrawingTool, DrawingsChart, drawings_json, parse_drawings};
use nalgo_charts::json::Json;

use super::{ChartHost, Flags};
use crate::abi::{len, with, word};

impl ChartHost {
    /// Sets the drawings from a JSON array in the text input, dropping unusable ones as the
    /// stored loader does; returns how many were kept.
    pub fn set_drawings(&mut self, text_len: usize) -> usize {
        let Some(raw) = self.text_value(text_len).and_then(Json::parse) else {
            return 0;
        };
        let drawings = parse_drawings(&raw);
        let kept = drawings.len();
        self.chart.set_drawings(drawings);
        kept
    }

    /// Writes the drawings as a JSON array to the output and returns its length.
    pub fn drawings(&mut self) -> usize {
        let text = drawings_json(self.chart.drawings()).to_string();
        self.write_out(&text);
        self.out.len()
    }

    /// Picks the drawing tool stored under the name in the text input; an empty, unreadable or
    /// unknown name stops drawing. True when a tool is now in use.
    pub fn set_tool(&mut self, name_len: usize) -> bool {
        let tool = self.text_value(name_len).and_then(DrawingTool::from_name);
        self.chart.set_tool(tool);
        tool.is_some()
    }

    /// Makes the change to drawings the object in the text input asks for; no flags, with nothing
    /// changed, when it does not read.
    pub fn edit_drawings(&mut self, len: usize) -> Flags {
        let ask = self.text_value(len).and_then(Json::parse);
        let done = ask.and_then(|ask| self.chart.edit_drawings(&ask));
        done.map_or_else(Flags::default, |response| self.respond(&response))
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

/// Sets the drawings from a JSON array in the text input; returns how many were kept.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_drawings(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| word(h.set_drawings(len(text_len))))
}

/// Writes the drawings as a JSON array to the output; returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_drawings(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.drawings()))
}

/// Picks the drawing tool stored under the name in the text input (`segment`,
/// `longPosition`); an empty or unknown name stops drawing. 1 when a tool is in use.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_tool(handle: *mut ChartHost, name_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_tool(len(name_len))))
}

/// Makes the change to drawings the object (JSON) in the text input asks for: a look, text, lock,
/// order, copy or removal; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_edit_drawings(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| h.edit_drawings(len(text_len)).0)
}

/// Takes back the last drawing change; 1 when the drawings changed and need saving.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_undo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.undo()))
}

/// Makes the last undone drawing change again; 1 when the drawings changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_redo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.redo()))
}

/// Keeps a copy of the selected drawing; 1 when one was selected.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_copy_drawing(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.copy_drawing()))
}

/// Pastes the copied drawing 5 bars later; 1 when the drawings changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_paste_drawing(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.paste_drawing()))
}

#[cfg(test)]
#[path = "host_drawings_tests.rs"]
mod tests;
