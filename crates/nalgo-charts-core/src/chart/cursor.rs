//! The pointer cursor that tells what a press would do.

use super::events::Gesture;
use super::{Chart, Layout};
use crate::paint::Point;

/// The pointer cursor a host shows over the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// The crosshair marks the spot.
    #[default]
    Cross,
    /// A row moves up and down: a pane divider, a trade line, an alert or the price axis.
    Rows,
    /// A drawing under the pointer can be moved.
    Move,
    /// The chart is being dragged.
    Grabbing,
    /// A button or a chart pattern to click.
    Press,
}

impl Chart {
    /// The cursor for where the pointer is and what it holds.
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// What the press in progress does.
    pub fn gesture(&self) -> &Gesture {
        &self.gesture
    }

    /// Whether the press in progress holds something to move or place, so a host leaves a resting
    /// finger on it instead of turning it into a crosshair.
    pub fn holding(&self) -> bool {
        match &self.gesture {
            Gesture::Idle | Gesture::Pan(_) | Gesture::Pinch { .. } => false,
            Gesture::Axis { .. } | Gesture::Brush(_) | Gesture::Divider(_) | Gesture::Place(_) => {
                true
            }
            Gesture::Drawing(held) => !held.fresh,
            Gesture::Plugin(held) => held.takes,
        }
    }

    /// The cursor of the gesture in progress; `None` while nothing is pressed.
    pub(super) fn held_cursor(&self) -> Option<Cursor> {
        match &self.gesture {
            Gesture::Idle => None,
            Gesture::Pan(pan) if pan.grab.moved => Some(Cursor::Grabbing),
            Gesture::Pan(_) | Gesture::Pinch { .. } | Gesture::Brush(_) | Gesture::Place(_) => {
                Some(Cursor::Cross)
            }
            Gesture::Axis { .. } | Gesture::Divider(_) => Some(Cursor::Rows),
            Gesture::Drawing(_) => Some(Cursor::Move),
            Gesture::Plugin(held) => Some(held.cursor),
        }
    }

    // What a press at `at` would take of the chart itself; plugins and drawings are asked after
    pub(super) fn cursor_at(&self, layout: &Layout, at: Point) -> Cursor {
        if self.auto_button(layout).is_some_and(|r| r.contains(at)) {
            return Cursor::Press;
        }
        if layout.axis.contains(at) && at.y <= layout.plot.bottom() {
            return Cursor::Rows;
        }
        Cursor::Cross
    }
}
