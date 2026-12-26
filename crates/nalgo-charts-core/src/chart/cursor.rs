//! The pointer cursor that tells what a press would do.

use super::events::Gesture;
use super::{Chart, Frame, Layout};
use crate::paint::Point;
use crate::trading::button_rects;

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
            Gesture::Axis { .. }
            | Gesture::Line(_)
            | Gesture::Alert(..)
            | Gesture::Brush(_)
            | Gesture::Divider(_)
            | Gesture::Place(_) => true,
            Gesture::Drawing(held) => !held.fresh,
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
            Gesture::Axis { .. } | Gesture::Line(_) | Gesture::Alert(..) | Gesture::Divider(_) => {
                Some(Cursor::Rows)
            }
            Gesture::Drawing(_) => Some(Cursor::Move),
        }
    }

    // What a press at `at` would take, apart from drawings, which the hover finds with it
    pub(super) fn cursor_at(&self, frame: &Frame, at: Point) -> Cursor {
        let layout = &frame.layout;
        if self.auto_button(layout).is_some_and(|r| r.contains(at)) {
            return Cursor::Press;
        }
        if layout.axis.contains(at) && at.y <= layout.plot.bottom() {
            return Cursor::Rows;
        }
        if !layout.plot.contains(at) {
            return Cursor::Cross;
        }
        let right = label_right(layout);
        let button = self.lines.lines().iter().any(|line| {
            let y = frame.price.y_of(self.lines.shown_price(line));
            let (_, buttons) = button_rects(line, &self.locale.words, right, y);
            buttons.iter().any(|(_, r)| r.contains(at))
        });
        if button {
            return Cursor::Press;
        }
        let reach = super::grab::LINE_REACH_PX;
        let line = self
            .lines
            .hit(at, reach, right, &frame.price, &self.locale.words);
        if line.is_some_and(|(l, _)| l.draggable) || self.alert_at(frame, at, reach).is_some() {
            return Cursor::Rows;
        }
        Cursor::Cross
    }
}

/// Right end of the trade line labels.
pub(crate) fn label_right(layout: &Layout) -> f64 {
    layout.plot.right() - 4.0
}
