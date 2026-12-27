//! Smooth live motion of the indicators: the forming bar's plots, fills and markers and the scales
//! of the indicator panes glide with the candle.

use super::motion::{SETTLE_PX, VIEW_SCALE_SLOWER, glide_scale};
use super::{Chart, Frame};

impl Chart {
    // Glides the scale of each indicator pane toward its fitted one, as the price scale does
    pub(super) fn step_panes(&mut self, target: &Frame, k: f64, dt: f64) -> (bool, bool) {
        let soft = 1.0 - (-dt / (self.motion.tau() * VIEW_SCALE_SLOWER)).exp();
        let (mut redraw, mut moving) = (false, false);
        for ((id, _), scale) in target.layout.panes.iter().zip(&target.panes) {
            let held = self.motion.panes.get(id).copied();
            let (glide, moved, going) = glide_scale(held, scale, self.base_revision, (k, soft));
            self.motion.panes.insert(id, glide);
            redraw |= moved;
            moving |= going;
        }
        (redraw, moving)
    }

    // Glides the newest row of each indicator toward the values of the last tick; a hidden one
    // and a replay land at once
    pub(super) fn step_studies(&mut self, target: &Frame, k: f64) -> (bool, bool) {
        let forming = self.bars.closed() < self.bars.len() && self.replay.is_none();
        let last = self.bars.len().checked_sub(1).filter(|_| forming);
        let panes = &target.layout.panes;
        let (mut redraw, mut moving) = (false, false);
        for (id, ind) in self.indicators.iter_mut() {
            let scale = if ind.overlay() {
                Some(&target.price)
            } else {
                let pane = panes.iter().position(|(p, _)| p == id);
                pane.and_then(|i| target.panes.get(i))
            };
            let Some(scale) = scale.filter(|_| ind.visible) else {
                ind.drop_glide();
                continue;
            };
            let far = |a: f64, b: f64| (scale.y_of(a) - scale.y_of(b)).abs() >= SETTLE_PX;
            let (moved, going) = ind.step_glide(last, k, far);
            redraw |= moved;
            moving |= going;
        }
        (redraw, moving)
    }

    // Draws every indicator at its real values again
    pub(super) fn land_studies(&mut self) {
        for indicator in self.indicators.values_mut() {
            indicator.drop_glide();
        }
    }
}

#[cfg(test)]
#[path = "study_motion_tests.rs"]
mod tests;
