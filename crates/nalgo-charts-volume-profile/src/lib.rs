//! The volume profile of the bars on screen, on the right of the price pane: a plugin of
//! nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_volume_profile::{VolumeProfile, VolumeProfileChart};
//!
//! let mut chart = Chart::new("5m", 300_000).with(VolumeProfile::default());
//! chart.set_volume_profile(24);
//! ```

mod rows;

use nalgo_charts_core::chart::{Chart, Frame};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Dash, Painter, Point, Rect, Stroke};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};

pub use rows::{Profile, VALUE_AREA_SHARE, profile};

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

/// The volume profile plugin; it shows nothing until rows are set.
#[derive(Clone, Copy, Debug, Default)]
pub struct VolumeProfile {
    rows: u16,
}

/// What a chart with the volume profile can do.
pub trait VolumeProfileChart {
    /// Shows the profile in `rows` rows, clamped to 4 to 200; 0 hides it. A chart without the
    /// plugin shows none.
    fn set_volume_profile(&mut self, rows: u16);

    /// Rows the profile is shown in, 0 while it is hidden.
    fn volume_profile(&self) -> u16;
}

fn shown_rows(rows: u16) -> u16 {
    match rows {
        0 => 0,
        n => n.clamp(MIN_PROFILE_ROWS, MAX_PROFILE_ROWS),
    }
}

impl VolumeProfileChart for Chart {
    fn set_volume_profile(&mut self, rows: u16) {
        self.with_plugin(|profile: &mut VolumeProfile, chart| {
            chart.touch();
            profile.rows = shown_rows(rows);
        });
    }

    fn volume_profile(&self) -> u16 {
        self.plugin::<VolumeProfile>().map_or(0, |p| p.rows)
    }
}

impl Plugin for VolumeProfile {
    fn id(&self) -> &'static str {
        "volume-profile"
    }

    fn hooks(&self) -> Hooks {
        Hooks::paint(Place::UnderBars)
    }

    fn rank(&self) -> u8 {
        rank::VOLUME_PROFILE
    }

    fn save(&self) -> Json {
        Json::Number(f64::from(self.rows))
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        chart.touch();
        self.rows = shown_rows(state.number().unwrap_or(0.0) as u16);
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        if self.rows > 0 && frame.layer.base() {
            draw(chart, frame, usize::from(self.rows), p);
        }
    }
}

fn draw(chart: &Chart, frame: &Frame, rows: usize, p: &mut dyn Painter) {
    // Closed bars only, so a tick leaves the profile alone and it moves once per bar
    let Some((from, to)) = chart.live_split(frame.visible).0 else {
        return;
    };
    let bars = chart.bars().as_slice().get(from..=to).unwrap_or_default();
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
                chart.theme.up.with_alpha(alpha),
            );
        }
        if down_w > 0.0 {
            p.fill_rect(
                Rect::new(right - up_w - down_w, y, down_w, h),
                chart.theme.down.with_alpha(alpha),
            );
        }
    }
    let poc = frame.price.y_of(profile.row_mid(profile.poc));
    p.stroke_path(
        &[Point::new(plot.x, poc), Point::new(plot.right(), poc)],
        Stroke {
            color: chart.theme.muted,
            width: 1.0,
            dash: Dash::Dashed,
        },
    );
}

#[cfg(test)]
mod tests;
