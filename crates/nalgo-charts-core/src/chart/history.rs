//! Undo and redo of drawing changes, and copy and paste of a drawing. The copy stays in the
//! engine, so it works alike on every platform and never reaches the system clipboard.

use super::Chart;
use super::events::{ChartEvent, Response};
use crate::drawings::SavedDrawing;

/// Most drawing changes kept for undo.
pub const MAX_UNDO: usize = 50;
/// Bars a pasted drawing moves later in time than its copy.
const PASTE_SHIFT_BARS: f64 = 5.0;

/// Drawing lists before and after changes, newest last.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    undo: Vec<Vec<SavedDrawing>>,
    redo: Vec<Vec<SavedDrawing>>,
    copied: Option<SavedDrawing>,
}

impl History {
    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

impl Chart {
    /// Records the drawings as they were before a change made on the chart.
    pub(super) fn remember(&mut self, before: Vec<SavedDrawing>) {
        if self.history.undo.len() >= MAX_UNDO {
            self.history.undo.remove(0);
        }
        self.history.undo.push(before);
        self.history.redo.clear();
    }

    /// Takes back the last drawing change; false when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.history.undo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.drawings, before);
        self.history.redo.push(now);
        self.after_history();
        true
    }

    /// Makes the last undone change again; false when there is none.
    pub fn redo(&mut self) -> bool {
        let Some(after) = self.history.redo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.drawings, after);
        self.history.undo.push(now);
        self.after_history();
        true
    }

    /// Changes that undo and redo would take back or make again.
    pub fn history_depth(&self) -> (usize, usize) {
        (self.history.undo.len(), self.history.redo.len())
    }

    /// Keeps a copy of the selected drawing; false when none is selected.
    pub fn copy_drawing(&mut self) -> bool {
        let copied = self
            .selected
            .as_deref()
            .and_then(|id| self.drawings.iter().find(|d| d.id == id))
            .cloned();
        let found = copied.is_some();
        if found {
            self.history.copied = copied;
        }
        found
    }

    /// Adds the copied drawing again, 5 bars later, with a new id, and selects it; false when
    /// nothing was copied or its points cannot move.
    pub fn paste_drawing(&mut self) -> bool {
        let Some(copied) = self.history.copied.clone() else {
            return false;
        };
        let pasted = self.add_copy(&copied);
        if let Some(pasted) = &pasted {
            self.history.copied = Some(pasted.clone());
        }
        pasted.is_some()
    }

    // Adds a drawing again, 5 bars later, with a new id, and selects it
    pub(super) fn add_copy(&mut self, of: &SavedDrawing) -> Option<SavedDrawing> {
        let points: Option<Vec<_>> = of
            .points
            .iter()
            .map(|p| {
                let index = self.bars.index_of_time(p.timestamp) + PASTE_SHIFT_BARS;
                Some(crate::drawings::DrawingPoint {
                    timestamp: self.bars.time_at(index)?,
                    value: p.value,
                })
            })
            .collect();
        let points = points?;
        let before = self.drawings.clone();
        self.touch();
        self.drawing_seq += 1;
        let first = points.first().map_or(0, |p| p.timestamp.unsigned_abs());
        let copy = SavedDrawing {
            id: format!("d{first:x}{:x}", self.drawing_seq),
            points,
            locked: false,
            ..of.clone()
        };
        self.selected = Some(copy.id.clone());
        self.drawings.push(copy.clone());
        self.remember(before);
        Some(copy)
    }

    fn after_history(&mut self) {
        self.touch();
        if let Some(id) = &self.selected
            && !self.drawings.iter().any(|d| &d.id == id)
        {
            self.selected = None;
        }
    }

    pub(super) fn history_response(&self, changed: bool) -> Response {
        if changed {
            Response::all(vec![
                ChartEvent::DrawingsChanged,
                ChartEvent::DrawingSelected(self.selected.clone()),
            ])
        } else {
            Response::default()
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
