//! Dragging the view: pans along time, frees the price scale once a drag goes clearly up or
//! down, and hands its speed over when a finger lifts.

use super::events::{Gesture, Pan, Pointer, PointerType, Response};
use super::{Chart, Layout};
use crate::paint::{GLYPH_ADVANCE, Point, Rect};

/// Pixels a drag travels up or down, more than it does sideways, before it frees the price scale.
const FREE_PX: f64 = 24.0;
/// Longest gap between two clicks on the price axis that count as a double click, in
/// milliseconds.
const DOUBLE_CLICK_MS: f64 = 400.0;
/// What the button that fits the price scale says, and the space beside it, in pixels.
pub(crate) const AUTO: &str = "AUTO";
const AUTO_PAD_PX: f64 = 10.0;

impl Chart {
    /// Where the button that fits the price scale again sits, while a hand has moved the scale:
    /// at the end of the time axis, since hosts keep a control in the corner beside it.
    pub(crate) fn auto_button(&self, layout: &Layout) -> Option<Rect> {
        self.manual.is_some().then(|| {
            let (axis, time) = (layout.axis, layout.time_axis);
            let glyphs = AUTO.len() as f64 * self.text_px() * GLYPH_ADVANCE;
            let wide = (glyphs + 2.0 * AUTO_PAD_PX).min(time.width);
            let x = if axis.x > time.x {
                time.right() - wide
            } else {
                time.x
            };
            Rect::new(x, time.y, wide, time.height)
        })
    }

    pub(super) fn move_pan(&mut self, p: &Pointer) -> Response {
        let clock = self.clock;
        let Gesture::Pan(pan) = &mut self.gesture else {
            return Response::default();
        };
        let began = !pan.grab.moved;
        if pan.grab.travel(p.at).is_none() {
            return Response::default();
        }
        if began {
            (pan.last, pan.turn) = (pan.grab.from, pan.grab.from);
        }
        let (dx, dy) = (p.at.x - pan.last.x, p.at.y - pan.last.y);
        pan.last = p.at;
        // The up or down travel counts from the last clearly sideways stretch
        let (across, along) = ((p.at.x - pan.turn.x).abs(), (p.at.y - pan.turn.y).abs());
        if across > along && across > FREE_PX {
            pan.turn = p.at;
        }
        let free = pan.on_price && along >= FREE_PX && along >= across;
        let on_price = pan.on_price;
        self.track.push(clock, p.at.x);
        if self.manual.is_some() {
            if on_price {
                // The stored scale moves, not the shown one, which is held to device pixels
                self.manual = Some(self.target_frame().price.shifted(dy));
            }
        } else if free && !self.bars.is_empty() {
            self.manual = Some(self.frame().price);
        }
        self.pan_now(dx)
    }

    pub(super) fn end_pan(&mut self, pan: &Pan, p: &Pointer) {
        // A mouse holds its place when released; a finger throws the chart
        if pan.grab.moved && p.device != PointerType::Mouse {
            let speed = self.track.speed(self.clock);
            if speed != 0.0 {
                self.flick(speed);
            }
        }
    }

    pub(super) fn move_axis(&mut self, at: Point) -> Response {
        let Gesture::Axis { grab, last_y } = &mut self.gesture else {
            return Response::default();
        };
        let began = !grab.moved;
        if grab.travel(at).is_none() {
            return Response::default();
        }
        if began {
            *last_y = grab.from.y;
        }
        let dy = at.y - *last_y;
        *last_y = at.y;
        let price = if self.manual.is_some() {
            self.target_frame().price
        } else {
            self.frame().price
        };
        let stretched = price.stretched((dy * 0.01).exp());
        self.lock_to(&stretched);
        self.manual = Some(stretched);
        Response::redraw()
    }

    /// Fits the price scale again on the second of two quick clicks on the price axis.
    pub(super) fn click_axis(&mut self) -> Response {
        let double = self
            .axis_click
            .is_some_and(|t| self.clock - t <= DOUBLE_CLICK_MS);
        self.axis_click = (!double && self.clock.is_finite()).then_some(self.clock);
        if double {
            self.fit_price();
        }
        Response::redraw()
    }
}
