//! Which bars are on screen and how wide each is: pan, zoom about a point and the fitted reset.

use crate::number::within;

/// Bar width plus gap a chart opens with and a reset keeps on an unmeasured pane.
pub const RESET_BAR_SPACE: f64 = 10.0;
/// Narrowest bar space a reset gives, where a candle still shows a body beside its wick.
pub const MIN_FIT_BAR_SPACE: f64 = 6.0;
/// Widest bar space a reset gives, so a few bars on a wide pane stay candles, not blocks.
pub const MAX_FIT_BAR_SPACE: f64 = 14.0;
/// Narrowest bar space zooming out reaches.
pub const MIN_BAR_SPACE: f64 = 1.0;
/// Widest bar space zooming in reaches.
pub const MAX_BAR_SPACE: f64 = 50.0;
/// Empty space after the newest bar when the view is at home, in pixels.
pub const HOME_GAP_PX: f64 = 80.0;
/// Distance from home at which a glide there lands, in pixels.
const HOME_SETTLE_PX: f64 = 0.25;
/// Bars that always stay on screen however far the view is panned.
pub const KEEP_VISIBLE: f64 = 2.0;

/// Bar space that lays the bars across the plot, held to a readable width either way.
pub fn fitted_bar_space(plot_width: f64, bar_count: usize) -> f64 {
    if plot_width.is_nan() || plot_width <= 0.0 || bar_count < 1 {
        return RESET_BAR_SPACE;
    }
    (plot_width / bar_count as f64).clamp(MIN_FIT_BAR_SPACE, MAX_FIT_BAR_SPACE)
}

/// The horizontal view of a plot `width` pixels wide over `count` bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    bar_space: f64,
    // Empty bars between the newest bar and the right edge; negative when panned into history
    gap: f64,
    // Bars the drawing still trails its resting place by after a bar opened, gliding to zero,
    // with the inner stage of that glide; pans, zooms and resets drop it
    shift: f64,
    shift_inner: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            bar_space: RESET_BAR_SPACE,
            gap: HOME_GAP_PX / RESET_BAR_SPACE,
            shift: 0.0,
            shift_inner: 0.0,
        }
    }
}

impl View {
    /// Pixels per bar.
    pub fn bar_space(&self) -> f64 {
        self.bar_space
    }

    /// Width of a candle body at `scale` device pixels per logical pixel: about 70% of the bar
    /// space in whole device pixels, as odd or even as the wick's so the wick sits in its middle.
    pub fn body_width(&self, scale: f64) -> f64 {
        let wick = scale.round().max(1.0);
        let w = (self.bar_space * 0.7 * scale).floor().max(wick);
        let w = if (w - wick) % 2.0 == 0.0 { w } else { w - 1.0 };
        w / scale
    }

    /// Whether the newest bar sits at its resting place by the right edge.
    pub fn at_home(&self) -> bool {
        (self.gap - HOME_GAP_PX / self.bar_space).abs() < 0.5
    }

    /// Center x of a (fractional) bar index.
    pub fn x_of(&self, index: f64, count: usize, width: f64) -> f64 {
        let newest = count as f64 - 1.0;
        width - (self.gap - self.shift + (newest - index) + 0.5) * self.bar_space
    }

    /// Fractional bar index under x.
    pub fn index_at(&self, x: f64, count: usize, width: f64) -> f64 {
        let newest = count as f64 - 1.0;
        newest - ((width - x) / self.bar_space - self.gap + self.shift - 0.5)
    }

    /// First and last bar index on screen, clamped to the bars; `None` when none shows.
    pub fn visible(&self, count: usize, width: f64) -> Option<(usize, usize)> {
        if count == 0 {
            return None;
        }
        let newest = count as i64 - 1;
        let from = (self.index_at(0.0, count, width) - 0.5).floor() as i64;
        let to = (self.index_at(width, count, width) + 0.5).ceil() as i64;
        let (from, to) = (from.max(0), to.min(newest));
        if from > to {
            return None;
        }
        Some((usize::try_from(from).ok()?, usize::try_from(to).ok()?))
    }

    /// Moves the view by a drag of `dx` pixels; dragging right reveals older bars. False when
    /// an end of the bars stopped it short.
    pub fn pan(&mut self, dx: f64, count: usize, width: f64) -> bool {
        // A pan during a slide starts from where the bars are drawn
        self.gap -= self.shift;
        self.drop_shift();
        self.gap -= dx / self.bar_space;
        let asked = self.gap;
        self.bound(count, width);
        self.gap == asked
    }

    /// Scales the bar space by `factor`, keeping the bar under `anchor_x` in place.
    pub fn zoom(&mut self, factor: f64, anchor_x: f64, count: usize, width: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let index = self.index_at(anchor_x, count, width);
        self.drop_shift();
        self.bar_space = (self.bar_space * factor).clamp(MIN_BAR_SPACE, MAX_BAR_SPACE);
        let newest = count as f64 - 1.0;
        self.gap = (width - anchor_x) / self.bar_space - (newest - index) - 0.5;
        self.bound(count, width);
    }

    /// The fitted view: bars sized to the plot, the newest bar at its resting place.
    pub fn reset(&mut self, count: usize, width: f64) {
        self.bar_space = fitted_bar_space(width - HOME_GAP_PX, count);
        self.gap = HOME_GAP_PX / self.bar_space;
        self.drop_shift();
    }

    /// Brings bars `from` to `to` on screen around the middle, zooming out when they do not fit.
    pub fn show(&mut self, from: f64, to: f64, count: usize, width: f64) {
        if width <= 0.0 || count == 0 {
            return;
        }
        self.drop_shift();
        let span = (to - from).max(1.0);
        // Three fifths of the plot, which leaves the bars around the span readable
        self.bar_space = self
            .bar_space
            .min(width * 0.6 / span)
            .clamp(MIN_BAR_SPACE, MAX_BAR_SPACE);
        let newest = count as f64 - 1.0;
        let home = HOME_GAP_PX / self.bar_space;
        let centered = width / 2.0 / self.bar_space - (newest - (from + to) / 2.0) - 0.5;
        // Never more empty space on the right than the resting place has
        self.gap = centered.min(home);
        self.bound(count, width);
    }

    /// Pixels from the newest bar to where a reset puts it; negative when it lies left of there.
    pub(crate) fn home_offset(&self) -> f64 {
        HOME_GAP_PX - (self.gap - self.shift) * self.bar_space
    }

    /// Moves the view a share `k` of the way to where a reset puts it; false once it landed.
    pub(crate) fn glide_home(&mut self, k: f64, count: usize, width: f64) -> bool {
        let from = self.home_offset() * (1.0 - k);
        let target = fitted_bar_space(width - HOME_GAP_PX, count);
        let ratio = (target / self.bar_space).ln() * (1.0 - k);
        // The zoom lands when the whole pane is within a fraction of a pixel of its width
        if from.abs() < HOME_SETTLE_PX && ratio.abs() * width < HOME_SETTLE_PX {
            self.reset(count, width);
            return false;
        }
        self.drop_shift();
        self.bar_space = target * (-ratio).exp();
        self.gap = (HOME_GAP_PX - from) / self.bar_space;
        true
    }

    /// Bars the drawing trails its resting place by while a slide after a new bar glides home.
    pub fn shift(&self) -> f64 {
        self.shift
    }

    /// Starts or extends the slide after a bar opened at home: the drawing holds where it was
    /// and glides one bar to its new place, at most `most` bars behind.
    pub(crate) fn slide_one(&mut self, most: f64) {
        self.shift = (self.shift + 1.0).min(most);
        self.shift_inner = (self.shift_inner + 1.0).min(most);
    }

    /// Moves the slide a share `k` of the way home through two stages; true while it still
    /// trails by `settle` bars or more, false once it landed.
    pub(crate) fn glide_shift(&mut self, k: f64, settle: f64) -> bool {
        self.shift_inner -= self.shift_inner * k;
        self.shift += (self.shift_inner - self.shift) * k;
        if self.shift.abs() < settle && self.shift_inner.abs() < settle {
            self.drop_shift();
            return false;
        }
        true
    }

    /// Lands the slide at once.
    pub(crate) fn drop_shift(&mut self) {
        self.shift = 0.0;
        self.shift_inner = 0.0;
    }

    /// Keeps the view still when a bar is added at the end: at home the newest bar stays in
    /// place, panned back the bars under the reader stay put.
    pub fn on_bar_added(&mut self) {
        self.on_bars_added(1.0);
    }

    /// As [`Self::on_bar_added`] for `added` bars at once, negative when bars went away.
    pub fn on_bars_added(&mut self, added: f64) {
        if !self.at_home() {
            self.gap -= added;
        }
    }

    // Holds at least a couple of bars on screen at either end
    fn bound(&mut self, count: usize, width: f64) {
        let most = width / self.bar_space - KEEP_VISIBLE;
        let least = KEEP_VISIBLE - count as f64;
        self.gap = if least > most {
            most
        } else {
            within(self.gap, least, most)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_a_span_centers_it_and_zooms_out_to_fit() {
        let (count, width) = (500, 800.0);
        let mut v = View::default();
        v.show(200.0, 220.0, count, width);
        assert_eq!(v.bar_space(), RESET_BAR_SPACE);
        assert!((v.x_of(210.0, count, width) - 400.0).abs() < 1e-6);
        v.show(100.0, 400.0, count, width);
        assert!(v.x_of(100.0, count, width) > 0.0 && v.x_of(400.0, count, width) < width);
        v.show(480.0, 499.0, count, width);
        assert!(v.at_home(), "the newest bars rest where a reset puts them");
    }

    #[test]
    fn fitted_bar_space_matches_the_web_charts() {
        assert_eq!(fitted_bar_space(0.0, 100), RESET_BAR_SPACE);
        assert_eq!(fitted_bar_space(f64::NAN, 100), RESET_BAR_SPACE);
        assert_eq!(fitted_bar_space(800.0, 0), RESET_BAR_SPACE);
        assert_eq!(fitted_bar_space(800.0, 100), 8.0);
        assert_eq!(fitted_bar_space(800.0, 1000), MIN_FIT_BAR_SPACE);
        assert_eq!(fitted_bar_space(800.0, 10), MAX_FIT_BAR_SPACE);
    }

    #[test]
    fn reset_puts_the_newest_bar_at_home() {
        let mut v = View::default();
        v.pan(500.0, 400, 880.0);
        assert!(!v.at_home());
        v.reset(100, 880.0);
        assert_eq!(v.bar_space(), 8.0);
        assert!(v.at_home());
        assert_eq!(v.x_of(99.0, 100, 880.0), 880.0 - 80.0 - 4.0);
    }

    #[test]
    fn x_and_index_are_inverse() {
        let v = View::default();
        let x = v.x_of(42.0, 100, 600.0);
        assert!((v.index_at(x, 100, 600.0) - 42.0).abs() < 1e-9);
    }

    #[test]
    fn visible_range_follows_the_pan() {
        let mut v = View::default();
        let (from, to) = v.visible(1000, 600.0).unwrap();
        assert_eq!(to, 999);
        assert!(from > 940 && from < 960);
        v.pan(200.0, 1000, 600.0);
        let (_, to) = v.visible(1000, 600.0).unwrap();
        assert!(to < 999);
        assert_eq!(v.visible(0, 600.0), None);
    }

    #[test]
    fn pan_keeps_bars_on_screen() {
        let mut v = View::default();
        v.pan(1.0e9, 50, 600.0);
        let (from, to) = v.visible(50, 600.0).unwrap();
        assert_eq!(from, 0);
        assert!(to <= 2);
        v.pan(-1.0e9, 50, 600.0);
        let (from, to) = v.visible(50, 600.0).unwrap();
        assert_eq!(to, 49);
        assert!(from >= 47);
    }

    #[test]
    fn zoom_keeps_the_anchor_bar_in_place() {
        let mut v = View::default();
        let before = v.index_at(300.0, 1000, 600.0);
        v.zoom(2.0, 300.0, 1000, 600.0);
        assert_eq!(v.bar_space(), 20.0);
        assert!((v.index_at(300.0, 1000, 600.0) - before).abs() < 1e-9);
        v.zoom(1000.0, 300.0, 1000, 600.0);
        assert_eq!(v.bar_space(), MAX_BAR_SPACE);
        v.zoom(f64::NAN, 300.0, 1000, 600.0);
        assert_eq!(v.bar_space(), MAX_BAR_SPACE);
    }

    #[test]
    fn a_new_bar_moves_the_view_only_at_home() {
        let mut home = View::default();
        home.on_bar_added();
        assert!(home.at_home());
        let mut back = View::default();
        back.pan(300.0, 1000, 600.0);
        let x = back.x_of(500.0, 1000, 600.0);
        back.on_bar_added();
        assert!((back.x_of(500.0, 1001, 600.0) - x).abs() < 1e-9);
    }

    #[test]
    fn bodies_are_odd_and_never_vanish() {
        let mut v = View::default();
        assert_eq!(v.body_width(1.0), 7.0);
        v.zoom(0.1, 0.0, 10, 100.0);
        assert_eq!(v.body_width(1.0), 1.0);
        v.zoom(12.0, 0.0, 10, 100.0);
        assert_eq!(v.bar_space(), 12.0);
        assert_eq!(v.body_width(1.0), 7.0);
        assert_eq!(v.body_width(2.0), 8.0);
    }
}
