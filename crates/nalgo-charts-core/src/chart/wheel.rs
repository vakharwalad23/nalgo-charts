//! Wheel, trackpad and pinch signals: scrolling up and down zooms about the pointer, sideways
//! pans. A run of scroll events is one gesture and keeps the axis it began with.

use super::Chart;
use super::events::Response;
use crate::paint::Point;

/// Longest gap between scroll events of one gesture, in milliseconds.
const RUN_GAP_MS: f64 = 120.0;
/// Events in a row that must go clearly the other way before a gesture changes its axis.
const TURN_EVENTS: u8 = 4;
/// How much larger the other axis must be for an event to count towards that.
const TURN_RATIO: f64 = 2.0;
/// Log of the zoom factor per scrolled pixel.
const ZOOM_PER_PX: f64 = 0.0015;
/// Most one event zooms by, as the log of its factor.
const ZOOM_MOST: f64 = 0.3;
/// Pixels an event that starts a gesture scrolls when it is a mouse wheel's notch: a trackpad
/// starts with a few.
const NOTCH_PX: f64 = 50.0;
/// Log of a pinch signal's factor from which it is a wheel notch with a modifier held.
const PINCH_NOTCH: f64 = 0.2;

/// The scroll gesture in progress.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WheelRun {
    last: f64,
    pans: bool,
    notched: bool,
    turned: u8,
}

impl Default for WheelRun {
    fn default() -> Self {
        Self {
            last: f64::NEG_INFINITY,
            pans: false,
            notched: false,
            turned: 0,
        }
    }
}

impl WheelRun {
    fn feed(&mut self, dx: f64, dy: f64, at_ms: f64) {
        let sideways = dx.abs() > dy.abs();
        // An event without a time compares false, so it never continues a gesture
        let goes_on = at_ms - self.last <= RUN_GAP_MS;
        if !goes_on {
            *self = Self {
                last: at_ms,
                pans: sideways,
                notched: dx.abs().max(dy.abs()) >= NOTCH_PX,
                turned: 0,
            };
            return;
        }
        self.last = at_ms;
        let (along, across) = if self.pans { (dx, dy) } else { (dy, dx) };
        if across.abs() > along.abs() * TURN_RATIO {
            self.turned += 1;
        } else {
            self.turned = 0;
        }
        if self.turned >= TURN_EVENTS {
            self.pans = !self.pans;
            self.turned = 0;
        }
    }
}

impl Chart {
    /// Handles a scroll of a host that has no event times: `wheel_at` without a time.
    pub fn wheel(&mut self, dx: f64, dy: f64, at: Point) -> Response {
        self.wheel_at(dx, dy, at, f64::NAN)
    }

    /// Handles a wheel or trackpad scroll at a point and at `time_ms`, a monotonic clock in
    /// milliseconds: vertical zooms about the point, horizontal pans. A mouse wheel's notches
    /// spread over a few frames, a trackpad's small steps apply at once.
    pub fn wheel_at(&mut self, dx: f64, dy: f64, at: Point, time_ms: f64) -> Response {
        if !dx.is_finite() || !dy.is_finite() {
            return Response::default();
        }
        self.touch_view();
        self.wheel.feed(dx, dy, time_ms);
        if self.wheel.pans {
            if self.wheel.notched {
                return self.ease_pan(-dx);
            }
            return self.pan_now(-dx);
        }
        let log = (-dy * ZOOM_PER_PX).clamp(-ZOOM_MOST, ZOOM_MOST);
        self.zoom_by(log, at.x, self.wheel.notched)
    }

    /// Handles a pinch signal that scales by `factor` about a point, as a trackpad sends it.
    pub fn pinch(&mut self, factor: f64, at: Point) -> Response {
        if !factor.is_finite() || factor <= 0.0 {
            return Response::default();
        }
        self.touch_view();
        let log = factor.ln();
        let eased = log.abs() >= PINCH_NOTCH;
        self.zoom_by(log.clamp(-ZOOM_MOST, ZOOM_MOST), at.x, eased)
    }
}

#[cfg(test)]
#[path = "wheel_tests.rs"]
mod tests;
