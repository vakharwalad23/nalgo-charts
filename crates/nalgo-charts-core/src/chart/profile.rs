//! The visible range volume profile on the right of the price pane.

use super::{Chart, Frame};
use crate::paint::{Dash, Painter, Point, Rect, Stroke};
use crate::volume_profile::profile;

/// Fewest rows a shown profile has.
pub const MIN_PROFILE_ROWS: u16 = 4;
/// Most rows a profile has.
pub const MAX_PROFILE_ROWS: u16 = 200;
/// Share of the plot width the longest row takes.
const PROFILE_WIDTH_SHARE: f64 = 0.25;
/// Opacity of rows inside the value area, and outside it.
const INSIDE_ALPHA: f64 = 0.4;
const OUTSIDE_ALPHA: f64 = 0.18;
/// Gap between rows, in pixels.
const ROW_GAP_PX: f64 = 1.0;

impl Chart {
    /// Shows the visible range volume profile in `rows` rows, clamped to 4 to 200; 0 hides it.
    pub fn set_volume_profile(&mut self, rows: u16) {
        self.touch();
        self.settings.volume_profile = match rows {
            0 => 0,
            n => n.clamp(MIN_PROFILE_ROWS, MAX_PROFILE_ROWS),
        };
    }

    pub(crate) fn draw_volume_profile(&self, p: &mut dyn Painter, frame: &Frame) {
        let rows = usize::from(self.settings.volume_profile);
        // Closed bars only, so a tick leaves the profile alone and it moves once per bar
        let Some((from, to)) = self.live_split(frame.visible).0.filter(|_| rows > 0) else {
            return;
        };
        let bars = self.bars.as_slice().get(from..=to).unwrap_or_default();
        let Some(profile) = profile(bars, rows) else {
            return;
        };
        let most = profile.most();
        if most <= 0.0 {
            return;
        }
        let plot = frame.layout.plot;
        let longest = plot.width * PROFILE_WIDTH_SHARE;
        let step = profile.row_height();
        let (lo, hi) = profile.value_area;
        for (row, &(up, down)) in profile.rows.iter().enumerate() {
            let bottom = profile.low + row as f64 * step;
            let y0 = frame.price.y_of(bottom + step);
            let y1 = frame.price.y_of(bottom);
            let h = ((y1 - y0).abs() - ROW_GAP_PX).max(1.0);
            let y = y0.min(y1);
            let alpha = if (lo..=hi).contains(&row) {
                INSIDE_ALPHA
            } else {
                OUTSIDE_ALPHA
            };
            let up_w = up / most * longest;
            let down_w = down / most * longest;
            let right = plot.right();
            if up_w > 0.0 {
                p.fill_rect(
                    Rect::new(right - up_w, y, up_w, h),
                    self.theme.up.with_alpha(alpha),
                );
            }
            if down_w > 0.0 {
                p.fill_rect(
                    Rect::new(right - up_w - down_w, y, down_w, h),
                    self.theme.down.with_alpha(alpha),
                );
            }
        }
        let poc = frame.price.y_of(profile.row_mid(profile.poc));
        p.stroke_path(
            &[Point::new(plot.x, poc), Point::new(plot.right(), poc)],
            Stroke {
                color: self.theme.muted,
                width: 1.0,
                dash: Dash::Dashed,
            },
        );
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
