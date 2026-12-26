//! View motion: a flick that runs out, wheel notches, zoom keys and pan keys spread over a few
//! frames, and the glide home. `advance` steps it; with smoothing off every change lands at once.

use super::Chart;
use super::events::{ChartEvent, Response};

/// Time constant of a flick running out, in milliseconds.
const FLICK_MS: f64 = 333.0;
/// Slowest release that starts a flick, in pixels per millisecond.
const FLICK_LEAST: f64 = 0.2;
/// Fastest flick, in pixels per millisecond.
const FLICK_MOST: f64 = 7.0;
/// Speed under which a flick ends, in pixels per millisecond.
const FLICK_END: f64 = 0.03;
/// Milliseconds of drag before the release that a flick's speed is measured over.
const FLICK_WINDOW_MS: f64 = 80.0;
/// Rest before the release, in milliseconds, after which the drag ends without a flick.
const FLICK_REST_MS: f64 = 50.0;
/// Time constant of a wheel notch, a zoom key or a pan key, in milliseconds.
const EASE_MS: f64 = 60.0;
/// Pan still to go that lands at once, in pixels.
const PAN_SETTLE_PX: f64 = 0.25;
/// Zoom still to go that lands at once, as the log of its factor.
const ZOOM_SETTLE: f64 = 2.0e-4;
/// Panes between the view and home that a reset still glides over.
const HOME_PANES: f64 = 3.0;
/// Least bars left of the screen at which older history is asked for.
const HISTORY_MARGIN: usize = 20;

/// Where the horizontal view still heads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Flow {
    // Flick speed in pixels per millisecond
    speed: f64,
    pan: f64,
    // Log of the zoom factor still to go, about `anchor`
    zoom: f64,
    anchor: f64,
    home: bool,
}

impl Flow {
    fn idle(&self) -> bool {
        self.speed == 0.0 && self.pan == 0.0 && self.zoom == 0.0 && !self.home
    }

    /// Whether a flick is running out.
    pub(crate) fn flicking(&self) -> bool {
        self.speed != 0.0
    }
}

/// Recent positions of a drag, which its release speed is read from.
#[derive(Clone, Debug, Default)]
pub(crate) struct Track(Vec<(f64, f64)>);

impl Track {
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// Adds a position at a time in milliseconds; an event without a time adds nothing.
    pub(crate) fn push(&mut self, at_ms: f64, x: f64) {
        if !at_ms.is_finite() {
            return;
        }
        self.0
            .retain(|(t, _)| *t < at_ms && at_ms - t <= FLICK_WINDOW_MS);
        self.0.push((at_ms, x));
    }

    /// Speed at a release in pixels per millisecond; zero after a rest or a slow drag.
    pub(crate) fn speed(&self, at_ms: f64) -> f64 {
        let (Some((t0, x0)), Some((t1, x1))) = (self.0.first(), self.0.last()) else {
            return 0.0;
        };
        // A release without a time compares false, so it never flicks
        let quick = at_ms - t1 <= FLICK_REST_MS;
        if !quick || t1 <= t0 {
            return 0.0;
        }
        let speed = (x1 - x0) / (t1 - t0);
        if speed.abs() < FLICK_LEAST {
            0.0
        } else {
            speed.clamp(-FLICK_MOST, FLICK_MOST)
        }
    }
}

impl Chart {
    /// Marks a change of what the base layer shows without landing the price scale, which goes on
    /// gliding to where it now belongs.
    pub fn touch_view(&mut self) {
        let before = self.base_revision;
        self.touch();
        self.motion.carry_scale(before, self.base_revision);
    }

    pub(crate) fn stop_flow(&mut self) {
        self.flow = Flow::default();
    }

    /// Runs the view on at a drag's release speed.
    pub(crate) fn flick(&mut self, speed: f64) {
        if self.motion.on() {
            self.flow = Flow {
                speed,
                ..Flow::default()
            };
        }
    }

    /// Pans by `dx` pixels over a few frames.
    pub(crate) fn ease_pan(&mut self, dx: f64) -> Response {
        if self.motion.on() {
            self.flow.speed = 0.0;
            self.flow.home = false;
            self.flow.pan += dx;
            return Response::redraw();
        }
        self.pan_now(dx)
    }

    /// Pans by `dx` pixels at once, ending every motion of the view but a zoom.
    pub(crate) fn pan_now(&mut self, dx: f64) -> Response {
        self.flow = Flow {
            zoom: self.flow.zoom,
            anchor: self.flow.anchor,
            ..Flow::default()
        };
        let width = self.layout().plot.width;
        self.view.pan(dx, self.bars.len(), width);
        self.history_check(width)
    }

    /// Zooms by the log of a factor about the chart column `anchor`, over a few frames when
    /// `eased`.
    pub(crate) fn zoom_by(&mut self, log: f64, anchor: f64, eased: bool) -> Response {
        if !log.is_finite() {
            return Response::default();
        }
        self.flow.speed = 0.0;
        self.flow.home = false;
        let plot = self.layout().plot;
        let anchor = anchor - plot.x;
        if eased && self.motion.on() {
            self.flow.zoom += log;
            self.flow.anchor = anchor;
            return Response::redraw();
        }
        self.flow.zoom = 0.0;
        let width = plot.width;
        self.view.zoom(log.exp(), anchor, self.bars.len(), width);
        self.history_check(width)
    }

    /// The fitted view: bars sized to the plot, the newest bar home, the price scale fitted. A
    /// smoothing chart glides there when it is near enough to follow.
    pub fn reset_view(&mut self) {
        let width = self.layout().plot.width;
        let near = self.view.home_offset().abs() <= width * HOME_PANES;
        if self.motion.on() && near && !self.bars.is_empty() {
            self.touch_view();
            self.fit_price();
            self.flow = Flow {
                home: true,
                ..Flow::default()
            };
        } else {
            self.land_view();
        }
    }

    /// Puts the view and the price scale where a reset does, at once.
    pub fn land_view(&mut self) {
        self.touch();
        self.stop_flow();
        let plot = self.layout().plot.width;
        self.view.reset(self.bars.len(), plot);
        self.manual = None;
        self.relock();
    }

    /// Brings the bars from one index to another on screen, with the prices fitted to them.
    pub fn show_bars(&mut self, from: f64, to: f64) {
        self.touch();
        self.stop_flow();
        let width = self.layout().plot.width;
        self.view.show(from, to, self.bars.len(), width);
        self.manual = None;
    }

    /// Whether the price scale was moved or stretched by hand and no longer fits the bars.
    pub fn price_scale_is_manual(&self) -> bool {
        self.manual.is_some()
    }

    /// Lets the price scale fit the bars again, gliding from where a hand left it.
    pub fn fit_price(&mut self) {
        if self.manual.is_none() {
            return;
        }
        let shown = self.frame().price;
        self.touch();
        self.manual = None;
        self.motion.start_scale(&shown, self.base_revision);
    }

    // Steps the view by `dt` milliseconds; whether it moved, still moves and wants older bars
    pub(crate) fn step_flow(&mut self, dt: f64) -> (bool, bool, bool) {
        if self.flow.idle() {
            return (false, false, false);
        }
        self.touch_view();
        let width = self.layout().plot.width;
        let count = self.bars.len();
        let mut flow = self.flow;
        let k = 1.0 - (-dt / EASE_MS).exp();
        if flow.speed != 0.0 {
            // The exact travel over the step, so the flick covers the same way at any frame rate
            let left = (-dt / FLICK_MS).exp();
            let free = self
                .view
                .pan(flow.speed * FLICK_MS * (1.0 - left), count, width);
            flow.speed *= left;
            if !free || flow.speed.abs() < FLICK_END {
                flow.speed = 0.0;
            }
        }
        if flow.pan != 0.0 {
            let step = settled(flow.pan, k, PAN_SETTLE_PX);
            let free = self.view.pan(step, count, width);
            flow.pan = if free { flow.pan - step } else { 0.0 };
        }
        if flow.zoom != 0.0 {
            let step = settled(flow.zoom, k, ZOOM_SETTLE);
            let before = self.view.bar_space();
            self.view.zoom(step.exp(), flow.anchor, count, width);
            let stuck = self.view.bar_space() == before;
            flow.zoom = if stuck { 0.0 } else { flow.zoom - step };
        }
        if flow.home {
            flow.home = self.view.glide_home(k, count, width);
        }
        self.flow = flow;
        let wants = !self.history_check(width).events.is_empty();
        (true, !flow.idle(), wants)
    }

    // Asks for older bars one screen before the oldest one shows, so a flick rarely reaches it
    pub(super) fn history_check(&mut self, width: f64) -> Response {
        let near = self
            .view
            .visible(self.bars.len(), width)
            .is_some_and(|(from, to)| from < HISTORY_MARGIN.max(to - from));
        if near && !self.history_asked && !self.bars.is_empty() {
            self.history_asked = true;
            return Response::with(ChartEvent::NeedHistory);
        }
        Response::redraw()
    }
}

// The share `k` of what is left, or all of it once that is within `settle`
fn settled(left: f64, k: f64, settle: f64) -> f64 {
    if left.abs() <= settle { left } else { left * k }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
