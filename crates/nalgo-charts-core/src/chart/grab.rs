//! Presses that hold something: how far they may shake before they drag, and trade lines and
//! alert lines that follow the pointer from where they were taken.

use super::cursor::label_right;
use super::events::{ChartEvent, Gesture, Pan, Pointer, PointerType, Response, RowGrab};
use super::{Chart, Frame};
use crate::paint::Point;
use crate::trading::button_rects;

/// Pixels a mouse press may travel and still count as a click.
const MOUSE_SLOP: f64 = 3.0;
/// Pixels a finger or stylus may travel and still count as a tap.
const TOUCH_SLOP: f64 = 8.0;
/// Pixels from a trade line or an alert that a mouse press still takes it.
pub(super) const LINE_REACH_PX: f64 = 6.0;
/// Pixels from a trade line or an alert that a finger still takes it.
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
    pub(super) fn new(p: &Pointer) -> Self {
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
    pub(super) fn travel(&mut self, at: Point) -> Option<Point> {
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

pub(super) fn line_reach(device: PointerType) -> f64 {
    match device {
        PointerType::Mouse => LINE_REACH_PX,
        PointerType::Touch | PointerType::Pen => LINE_TOUCH_REACH_PX,
    }
}

impl Chart {
    pub(super) fn press_line(&mut self, frame: &Frame, p: &Pointer) -> Option<Response> {
        let right = label_right(&frame.layout);
        for line in self.lines.lines() {
            let y = frame.price.y_of(self.lines.shown_price(line));
            let (_, buttons) = button_rects(line, &self.locale.words, right, y);
            if let Some((button, _)) = buttons.iter().find(|(_, r)| r.contains(p.at)) {
                return Some(Response::with(ChartEvent::LineButton {
                    id: line.id.clone(),
                    button: *button,
                }));
            }
        }
        let (line, label) = self.lines.hit(
            p.at,
            line_reach(p.device),
            right,
            &frame.price,
            &self.locale.words,
        )?;
        let row = frame.price.y_of(self.lines.shown_price(line));
        let (id, draggable, reason) = (line.id.clone(), line.draggable, line.lock_reason.clone());
        if draggable && self.lines.begin(&id) {
            self.gesture = Gesture::Line(RowGrab {
                grab: Grab::new(p),
                row,
                label,
            });
            return Some(Response::redraw());
        }
        self.gesture = Gesture::Idle;
        Some(Response::with(ChartEvent::LineLocked { id, reason }))
    }

    // Where a held row goes, or the pan the press turns into: a line moves only up and down, so
    // a sideways drag that began on one pans the chart unless it took the line by its label
    fn row_target(&mut self, p: &Pointer) -> Option<f64> {
        let row = match &mut self.gesture {
            Gesture::Line(row) | Gesture::Alert(_, row) => row,
            _ => return None,
        };
        let began = !row.grab.moved;
        let travel = row.grab.travel(p.at)?;
        let start = row.grab.from;
        if began && !row.label && travel_is_flat(row, p.at) {
            self.lines.cancel();
            self.gesture = Gesture::Pan(Pan::moving(p, start));
            return None;
        }
        Some(row.row + travel.y)
    }

    pub(super) fn move_line(&mut self, frame: &Frame, p: &Pointer) -> Response {
        match self.row_target(p) {
            Some(y) => {
                self.lines.drag_to(y, &frame.price);
                Response::redraw()
            }
            None => self.pan_if_turned(p),
        }
    }

    pub(super) fn move_alert(&mut self, frame: &Frame, p: &Pointer) -> Response {
        let Some(y) = self.row_target(p) else {
            return self.pan_if_turned(p);
        };
        if let Gesture::Alert(drag, _) = &mut self.gesture {
            drag.at = frame.price.value_at(y);
        }
        Response::redraw()
    }

    // The event that turned a held line into a pan moves the view as well
    fn pan_if_turned(&mut self, p: &Pointer) -> Response {
        if matches!(self.gesture, Gesture::Pan(_)) {
            return self.move_pan(p);
        }
        Response::default()
    }
}

fn travel_is_flat(row: &RowGrab, at: Point) -> bool {
    (at.x - row.grab.from.x).abs() > (at.y - row.grab.from.y).abs()
}

#[cfg(test)]
#[path = "grab_tests.rs"]
mod tests;
