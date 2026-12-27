//! Undo and redo of drawing changes, and copy and paste of a drawing. The copy stays in the
//! engine, so it works alike on every platform and never reaches the system clipboard.

use nalgo_charts_core::chart::{Chart, ChartEvent, MAX_UNDO, Response};

use super::{Drawings, ID, SavedDrawing, selected_event};

/// Bars a pasted drawing moves later in time than its copy.
const PASTE_SHIFT_BARS: f64 = 5.0;

/// Drawing lists before and after changes, newest last.
#[derive(Clone, Debug, Default)]
pub(super) struct History {
    undo: Vec<Vec<SavedDrawing>>,
    redo: Vec<Vec<SavedDrawing>>,
    copied: Option<SavedDrawing>,
}

impl History {
    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Swaps `list` for the drawings before the last change; false when there is none.
    pub(super) fn back(&mut self, list: &mut Vec<SavedDrawing>) -> bool {
        step(&mut self.undo, &mut self.redo, list)
    }

    /// Swaps `list` for the drawings before the last `back`; false when there is none.
    pub(super) fn forth(&mut self, list: &mut Vec<SavedDrawing>) -> bool {
        step(&mut self.redo, &mut self.undo, list)
    }
}

type Lists = Vec<Vec<SavedDrawing>>;

fn step(from: &mut Lists, to: &mut Lists, list: &mut Vec<SavedDrawing>) -> bool {
    let Some(kept) = from.pop() else {
        return false;
    };
    to.push(std::mem::replace(list, kept));
    true
}

impl Drawings {
    /// Records the drawings as they were before a change made on the chart.
    pub(super) fn remember(&mut self, chart: &mut Chart, before: Vec<SavedDrawing>) {
        if self.history.undo.len() >= MAX_UNDO {
            self.history.undo.remove(0);
        }
        self.history.undo.push(before);
        self.history.redo.clear();
        chart.note_change(ID);
    }

    /// Keeps a copy of the selected drawing; false when none is selected.
    pub(super) fn copy_drawing(&mut self) -> bool {
        let copied = self
            .selected
            .as_deref()
            .and_then(|id| self.list.iter().find(|d| d.id == id))
            .cloned();
        let found = copied.is_some();
        if found {
            self.history.copied = copied;
        }
        found
    }

    /// Adds the copied drawing again, 5 bars later, with a new id, and selects it; false when
    /// nothing was copied or its points cannot move.
    pub(super) fn paste_drawing(&mut self, chart: &mut Chart) -> bool {
        let Some(copied) = self.history.copied.clone() else {
            return false;
        };
        let pasted = self.add_copy(chart, &copied);
        if let Some(pasted) = &pasted {
            self.history.copied = Some(pasted.clone());
        }
        pasted.is_some()
    }

    // Adds a drawing again, 5 bars later, with a new id, and selects it
    pub(super) fn add_copy(
        &mut self,
        chart: &mut Chart,
        of: &SavedDrawing,
    ) -> Option<SavedDrawing> {
        let points: Option<Vec<_>> = of
            .points
            .iter()
            .map(|p| {
                let index = chart.bars().index_of_time(p.timestamp) + PASTE_SHIFT_BARS;
                Some(super::DrawingPoint {
                    timestamp: chart.bars().time_at(index)?,
                    value: p.value,
                })
            })
            .collect();
        let points = points?;
        let before = self.list.clone();
        chart.touch();
        let copy = SavedDrawing {
            id: self.new_id(points.first()),
            points,
            locked: false,
            ..of.clone()
        };
        self.selected = Some(copy.id.clone());
        self.list.push(copy.clone());
        self.remember(chart, before);
        Some(copy)
    }

    /// Settles what is selected once the list changed, and tells of the change.
    pub(super) fn after_history(&mut self, chart: &mut Chart, changed: bool) -> Response {
        if !changed {
            return Response::default();
        }
        chart.touch();
        let lost = |id: &String| !self.list.iter().any(|d| &d.id == id);
        if self.selected.as_ref().is_some_and(lost) {
            self.selected = None;
        }
        self.changed()
    }

    /// The events of a change to the drawings.
    pub(super) fn changed(&self) -> Response {
        Response::all(vec![
            ChartEvent::Changed(ID),
            selected_event(self.selected.clone()),
        ])
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
