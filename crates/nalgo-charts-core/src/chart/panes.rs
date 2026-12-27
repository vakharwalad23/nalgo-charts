//! Heights of the panes under the price pane: shares of the chart height kept per pane, and the divider a
//! pointer drags to move height between two neighbouring panes.

use super::events::{ChartEvent, Gesture, Pointer, PointerType, Response};
use super::frame::Layout;
use super::motion::{VIEW_SCALE_SLOWER, glide_scale};
use super::{Chart, Frame, TIME_AXIS_HEIGHT};
use crate::by_id::ById;
use crate::number::within;
use crate::paint::Point;

/// Least height of a pane under the price pane, in pixels.
pub const MIN_PANE_PX: f64 = 40.0;
/// Least height of the price pane, in pixels.
pub const MIN_PLOT_PX: f64 = 80.0;
/// Pixels from a divider a mouse press still takes it.
const DIVIDER_MOUSE_PX: f64 = 4.0;
/// Pixels from a divider a touch or pen press still takes it.
const DIVIDER_TOUCH_PX: f64 = 10.0;
/// Range a host may set a pane's share in.
const SHARE_RANGE: (f64, f64) = (0.02, 0.9);

/// Heights of the price pane and of the panes of `ids` in `h` pixels: each pane its stored
/// share or `default_share`, at least `MIN_PANE_PX`, all shrunk in proportion when they would
/// leave the price pane less than `MIN_PLOT_PX`.
pub(crate) fn pane_heights(
    ids: &[&str],
    shares: &ById<f64>,
    default_share: f64,
    h: f64,
) -> (f64, Vec<f64>) {
    let mut heights: Vec<f64> = ids
        .iter()
        .map(|id| {
            let share = shares.get(id).copied().unwrap_or(default_share);
            (h * share).floor().max(MIN_PANE_PX)
        })
        .collect();
    let total: f64 = heights.iter().sum();
    let room = (h - MIN_PLOT_PX).max(0.0);
    if total > room && total > 0.0 {
        for v in &mut heights {
            *v = (*v * room / total).floor();
        }
    }
    (h - heights.iter().sum::<f64>(), heights)
}

/// A divider drag in progress.
#[derive(Clone, Debug, PartialEq)]
pub struct DividerDrag {
    // Index of the pane under the divider; the one above is the price pane for 0
    index: usize,
    start_y: f64,
    ids: Vec<String>,
    plot: f64,
    heights: Vec<f64>,
    before: ById<f64>,
}

impl Chart {
    /// A pane's stored height as a share of the chart height above the time axis; `None` when it
    /// takes the default.
    pub fn pane_share(&self, id: &str) -> Option<f64> {
        self.pane_shares.get(id).copied()
    }

    /// Stores a pane's height as a share of the chart height, held to 0.02..=0.9, or returns it
    /// to the default with `None` or a value that is not finite.
    pub fn set_pane_share(&mut self, id: &str, share: Option<f64>) {
        self.touch();
        match share.filter(|s| s.is_finite()) {
            Some(s) => {
                self.pane_shares
                    .insert(id, s.clamp(SHARE_RANGE.0, SHARE_RANGE.1));
            }
            None => {
                self.pane_shares.remove(id);
            }
        }
    }

    // Glides the scale of each pane toward its fitted one, as the price scale does
    pub(super) fn step_panes(&mut self, target: &Frame, k: f64, dt: f64) -> (bool, bool) {
        let soft = 1.0 - (-dt / (self.motion.tau() * VIEW_SCALE_SLOWER)).exp();
        let (mut redraw, mut moving) = (false, false);
        let shown = &target.layout.panes;
        self.motion
            .panes
            .retain(|id| shown.iter().any(|(pane, _)| pane == id));
        for ((id, _), scale) in target.layout.panes.iter().zip(&target.panes) {
            let held = self.motion.panes.get(id).copied();
            let (glide, moved, going) = glide_scale(held, scale, self.base_revision, (k, soft));
            self.motion.panes.insert(id, glide);
            redraw |= moved;
            moving |= going;
        }
        (redraw, moving)
    }

    /// The index of the pane whose top divider lies under a press by `device` at `at`.
    pub(crate) fn divider_at(
        &self,
        layout: &Layout,
        at: Point,
        device: PointerType,
    ) -> Option<usize> {
        let reach = match device {
            PointerType::Mouse => DIVIDER_MOUSE_PX,
            PointerType::Touch | PointerType::Pen => DIVIDER_TOUCH_PX,
        };
        if at.x < layout.plot.x || at.x > layout.plot.right() {
            return None;
        }
        layout
            .panes
            .iter()
            .position(|(_, r)| (at.y - r.y).abs() <= reach)
    }

    pub(crate) fn press_divider(&mut self, layout: &Layout, p: &Pointer) -> Option<Response> {
        let index = self.divider_at(layout, p.at, p.device)?;
        self.crosshair = None;
        self.gesture = Gesture::Divider(DividerDrag {
            index,
            start_y: p.at.y,
            ids: layout.panes.iter().map(|(id, _)| id.clone()).collect(),
            plot: layout.plot.height,
            heights: layout.panes.iter().map(|(_, r)| r.height).collect(),
            before: self.pane_shares.clone(),
        });
        Some(Response::redraw())
    }

    pub(crate) fn move_divider(&mut self, at: Point) -> Response {
        let Gesture::Divider(drag) = &self.gesture else {
            return Response::default();
        };
        let h = (self.height - TIME_AXIS_HEIGHT).max(1.0);
        let (Some(below), Some(id)) = (drag.heights.get(drag.index), drag.ids.get(drag.index))
        else {
            return Response::default();
        };
        let above_id = drag.index.checked_sub(1).and_then(|k| drag.ids.get(k));
        let (above, above_min) = match drag.index.checked_sub(1) {
            None => (drag.plot, MIN_PLOT_PX),
            Some(k) => (drag.heights.get(k).copied().unwrap_or(0.0), MIN_PANE_PX),
        };
        let (lo, hi) = (above_min - above, below - MIN_PANE_PX);
        let dy = if lo <= hi {
            within(at.y - drag.start_y, lo, hi).round()
        } else {
            0.0
        };
        let mut shares = drag.before.clone();
        shares.insert(id, (below - dy) / h);
        if let Some(above_id) = above_id {
            shares.insert(above_id, (above + dy) / h);
        }
        self.pane_shares = shares;
        Response::redraw()
    }

    pub(crate) fn end_divider(&mut self, drag: DividerDrag, cancelled: bool) -> Response {
        if cancelled {
            self.pane_shares = drag.before;
            return Response::redraw();
        }
        if self.pane_shares == drag.before {
            return Response::redraw();
        }
        Response::with(ChartEvent::PanesResized)
    }
}

#[cfg(test)]
#[path = "panes_tests.rs"]
mod tests;
