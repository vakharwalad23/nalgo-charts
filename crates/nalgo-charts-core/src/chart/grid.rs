//! The device pixel grid: where bars, lines and bodies sit so that a pan moves the whole picture
//! by the same whole number of device pixels, at any display scale.

use super::{Chart, Frame};

/// Range a host may set the device scale in.
const SCALE_RANGE: (f64, f64) = (0.25, 8.0);

impl Chart {
    /// Sets the device pixels per logical pixel the host draws at, which bars align to; a value
    /// that is not finite or not positive counts as 1.
    pub fn set_device_scale(&mut self, scale: f64) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1)
        } else {
            1.0
        };
        if scale.to_bits() != self.pixel.to_bits() {
            self.touch_view();
            self.pixel = scale;
        }
    }

    /// Device pixels per logical pixel.
    pub fn device_scale(&self) -> f64 {
        self.pixel
    }

    /// Width of a wick: one logical pixel held to whole device pixels.
    pub(crate) fn wick_width(&self) -> f64 {
        self.pixel.round().max(1.0) / self.pixel
    }

    /// Width of a candle body, an even number of device pixels wider than its wick.
    pub(crate) fn body_width(&self) -> f64 {
        self.view.body_width(self.pixel)
    }

    // Center of the newest bar with its wick's left edge on a device pixel. Rounding this one
    // position, not every bar's own, is what keeps neighbours from moving by different amounts
    fn origin(&self, frame: &Frame) -> f64 {
        let half = self.wick_width() / 2.0;
        let count = self.bars.len();
        let x = self
            .view
            .x_of(count as f64 - 1.0, count, frame.layout.plot.width);
        ((frame.layout.plot.x + x - half) * self.pixel).round() / self.pixel + half
    }

    /// Center x of the bar at `i` for shapes with vertical edges, on the device pixel grid.
    pub fn bar_x(&self, frame: &Frame, i: usize) -> f64 {
        self.bar_xs(frame)(i)
    }

    /// `bar_x` for a loop over many bars.
    #[inline]
    pub fn bar_xs(&self, frame: &Frame) -> impl Fn(usize) -> f64 {
        let (origin, pixel) = (self.origin(frame), self.pixel);
        let (newest, space) = (self.bars.len() as f64 - 1.0, self.view.bar_space());
        move |i| origin - ((newest - i as f64) * space * pixel).round() / pixel
    }

    /// Center x of a fractional bar index for lines, fills and drawings: exact within the
    /// picture, which itself moves by whole device pixels.
    pub fn x_at(&self, frame: &Frame, index: f64) -> f64 {
        self.xs_at(frame)(index)
    }

    /// `x_at` for a loop over many bars.
    #[inline]
    pub fn xs_at(&self, frame: &Frame) -> impl Fn(f64) -> f64 + use<> {
        let origin = self.origin(frame);
        let (newest, space) = (self.bars.len() as f64 - 1.0, self.view.bar_space());
        move |index| origin - (newest - index) * space
    }

    /// Fractional bar index under x, the inverse of `x_at`.
    pub fn index_at(&self, frame: &Frame, x: f64) -> f64 {
        let newest = self.bars.len() as f64 - 1.0;
        newest - (self.origin(frame) - x) / self.view.bar_space()
    }

    /// Nearest whole bar index under x, which may lie outside the bars.
    pub fn bar_at(&self, frame: &Frame, x: f64) -> i64 {
        self.index_at(frame, x).round() as i64
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
