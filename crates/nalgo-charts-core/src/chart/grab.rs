//! Presses that hold something: how far they may shake before they drag, and lines that
//! follow the pointer from where they were taken.

use super::Chart;
use super::cursor::Cursor;
use super::events::{Gesture, Hold, Pan, Pointer, PointerType, Response, RowGrab};
use crate::paint::Point;

/// Pixels a mouse press may travel and still count as a click.
const MOUSE_SLOP: f64 = 3.0;
/// Pixels a finger or stylus may travel and still count as a tap.
const TOUCH_SLOP: f64 = 8.0;
/// Pixels from a line that a mouse press still takes it.
const LINE_REACH_PX: f64 = 6.0;
/// Pixels from a line that a finger still takes it.
const LINE_TOUCH_REACH_PX: f64 = 10.0;

/// A press that starts to drag once it leaves its slop, measured from there, so nothing jumps
/// when it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    /// Where the press began, then where it left the slop.
    pub from: Point,
    slop: f64,
    /// Whether it left the slop.
    pub moved: bool,
}

impl Grab {
    /// A press that has not moved.
    pub fn new(p: &Pointer) -> Self {
        let slop = match p.device {
            PointerType::Mouse => MOUSE_SLOP,
            PointerType::Touch | PointerType::Pen => TOUCH_SLOP,
        };
        Self {
            from: p.at,
            slop,
            moved: false,
        }
    }

    /// The travel from where the press left its slop to `at`; `None` while inside it.
    pub fn travel(&mut self, at: Point) -> Option<Point> {
        let (dx, dy) = (at.x - self.from.x, at.y - self.from.y);
        if self.moved {
            return Some(Point::new(dx, dy));
        }
        let far = self.from.distance(at);
        if far <= self.slop {
            return None;
        }
        self.moved = true;
        let share = self.slop / far;
        self.from = Point::new(self.from.x + dx * share, self.from.y + dy * share);
        Some(Point::new(at.x - self.from.x, at.y - self.from.y))
    }
}

/// Where a held row goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    /// Nowhere: the press still rests.
    Resting,
    /// To this row.
    Row(f64),
    /// Nowhere: the press left sideways from here, which pans the chart.
    Sideways(Point),
}

impl RowGrab {
    /// A press on a line at `row`, by its label or not.
    pub fn new(p: &Pointer, row: f64, label: bool) -> Self {
        let grab = Grab::new(p);
        Self { grab, row, label }
    }

    /// Follows the pointer: a line moves only up and down, so a sideways drag that began on one
    /// pans the chart unless it took the line by its label.
    pub fn follow(&mut self, p: &Pointer) -> Follow {
        let began = !self.grab.moved;
        let Some(travel) = self.grab.travel(p.at) else {
            return Follow::Resting;
        };
        let from = self.grab.from;
        let flat = (p.at.x - from.x).abs() > (p.at.y - from.y).abs();
        if began && !self.label && flat {
            return Follow::Sideways(from);
        }
        Follow::Row(self.row + travel.y)
    }
}

/// Pixels from a line that a press still takes it.
pub fn line_reach(device: PointerType) -> f64 {
    match device {
        PointerType::Mouse => LINE_REACH_PX,
        PointerType::Touch | PointerType::Pen => LINE_TOUCH_REACH_PX,
    }
}

impl Chart {
    /// Turns the press a plugin held into a pan that began at `from`.
    pub fn pan_from(&mut self, p: &Pointer, from: Point) -> Response {
        self.gesture = Gesture::Pan(Pan::moving(p, from));
        self.move_pan(p)
    }

    /// Gives the press being handled to the plugin `by` until it is released.
    pub fn hold(&mut self, by: &'static str, cursor: Cursor, takes: bool) {
        self.gesture = Gesture::Plugin(Hold { by, cursor, takes });
    }

    /// Ends the press the plugin `by` holds, if it holds one.
    pub fn end_hold(&mut self, by: &str) {
        if matches!(&self.gesture, Gesture::Plugin(h) if h.by == by) {
            self.gesture = Gesture::Idle;
        }
    }
}
