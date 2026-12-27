//! Undo and redo across plugins: each plugin keeps its own changes, the chart the order they came
//! in.

use super::events::Response;
use super::{Chart, Key};

/// Most changes kept for undo.
pub const MAX_UNDO: usize = 50;

/// The ids of the plugins that made each change, newest last.
#[derive(Clone, Debug, Default)]
pub(super) struct Order {
    undo: Vec<&'static str>,
    redo: Vec<&'static str>,
}

impl Chart {
    /// Notes a change the plugin `by` keeps and can take back. It ends what could be made again.
    pub fn note_change(&mut self, by: &'static str) {
        let order = &mut self.order;
        if order.undo.len() >= MAX_UNDO {
            order.undo.remove(0);
        }
        order.undo.push(by);
        order.redo.clear();
    }

    /// Forgets the changes of the plugin `by`, as after it took a saved state.
    pub fn forget_changes(&mut self, by: &str) {
        self.order.undo.retain(|id| *id != by);
        self.order.redo.retain(|id| *id != by);
    }

    /// Takes back the last change, whichever plugin made it; nothing to draw when there is none.
    pub fn undo(&mut self) -> Response {
        while let Some(by) = self.order.undo.pop() {
            let response = self.tell_holder(by, &mut |plugin, chart| plugin.undo(chart));
            if response.redraw {
                self.order.redo.push(by);
                return response;
            }
        }
        Response::default()
    }

    /// Makes the last undone change again; nothing to draw when there is none.
    pub fn redo(&mut self) -> Response {
        while let Some(by) = self.order.redo.pop() {
            let response = self.tell_holder(by, &mut |plugin, chart| plugin.redo(chart));
            if response.redraw {
                self.order.undo.push(by);
                return response;
            }
        }
        Response::default()
    }

    /// How many changes undo and redo would take back or make again.
    pub fn history_depth(&self) -> (usize, usize) {
        (self.order.undo.len(), self.order.redo.len())
    }

    // Ctrl or Cmd with Z, and with Shift+Z or Y for redo
    pub(super) fn history_key(&mut self, key: &Key) -> Option<Response> {
        let m = key.modifiers;
        let command = (m.ctrl || m.meta) && !m.alt;
        match key.code.as_str() {
            "KeyZ" if command && !m.shift => Some(self.undo()),
            "KeyZ" | "KeyY" if command => Some(self.redo()),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
