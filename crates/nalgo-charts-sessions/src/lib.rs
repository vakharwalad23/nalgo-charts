//! Shaded and labelled time ranges on the bars, such as an opening auction: a plugin of
//! nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_sessions::{Sessions, SessionsChart, TimeBand};
//!
//! let mut chart = Chart::new("5m", 300_000).with(Sessions::default());
//! chart.set_bands(vec![TimeBand {
//!     from: 1_792_122_300_000,
//!     to: 1_792_123_200_000,
//!     label: "Opening auction".into(),
//! }]);
//! ```

mod place;

use nalgo_charts_core::chart::{Chart, Frame};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rect, TextStyle};
use nalgo_charts_core::plugin::{Change, Hooks, Place, Plugin, rank};

pub use place::{PlacedBand, TimeBand, place_bands};

/// The sessions plugin: bands shaded over the whole height of the price pane.
#[derive(Clone, Debug)]
pub struct Sessions {
    bands: Vec<TimeBand>,
    // The bands on the bars of the chart
    placed: Vec<PlacedBand>,
    shown: bool,
}

impl Default for Sessions {
    fn default() -> Self {
        Self {
            bands: Vec::new(),
            placed: Vec::new(),
            shown: true,
        }
    }
}

impl Sessions {
    fn place(&mut self, chart: &Chart) {
        let times: Vec<i64> = chart.bars().as_slice().iter().map(|b| b.time).collect();
        self.placed = place_bands(&self.bands, &times, chart.bars().period_ms());
    }
}

/// What a chart with sessions can do. A chart without the plugin shows no bands.
pub trait SessionsChart {
    /// Shades these time ranges in place of the earlier ones.
    fn set_bands(&mut self, bands: Vec<TimeBand>);

    /// Bands snapped to the bars.
    fn placed_bands(&self) -> &[PlacedBand];

    /// Shows or hides the bands; they are shown at first.
    fn set_bands_visible(&mut self, on: bool);

    /// Whether the bands are shown.
    fn bands_visible(&self) -> bool;
}

impl SessionsChart for Chart {
    fn set_bands(&mut self, bands: Vec<TimeBand>) {
        self.with_plugin(|sessions: &mut Sessions, chart| {
            chart.touch();
            sessions.bands = bands;
            sessions.place(chart);
        });
    }

    fn placed_bands(&self) -> &[PlacedBand] {
        self.plugin::<Sessions>().map_or(&[], |s| &s.placed)
    }

    fn set_bands_visible(&mut self, on: bool) {
        self.with_plugin(|sessions: &mut Sessions, chart| {
            if sessions.shown != on {
                chart.touch_view();
                sessions.shown = on;
            }
        });
    }

    fn bands_visible(&self) -> bool {
        self.plugin::<Sessions>().is_some_and(|s| s.shown)
    }
}

impl Plugin for Sessions {
    fn id(&self) -> &'static str {
        "sessions"
    }

    fn hooks(&self) -> Hooks {
        Hooks::paint(Place::UnderVolume) | Hooks::BARS
    }

    fn rank(&self) -> u8 {
        rank::SESSIONS
    }

    // The bands come from the host each time; the reader only shows or hides them
    fn save(&self) -> Json {
        Json::object([("shown", Json::Bool(self.shown))])
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        chart.touch();
        self.shown = state.get("shown").and_then(Json::bool).unwrap_or(true);
    }

    fn bars(&mut self, chart: &mut Chart, change: Change) {
        if !matches!(change, Change::Updated | Change::Calendar) {
            self.place(chart);
        }
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        if self.shown && frame.layer.base() {
            draw(&self.placed, chart, frame, p);
        }
    }
}

fn draw(placed: &[PlacedBand], chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
    let plot = frame.layout.plot;
    let half = chart.view().bar_space() / 2.0;
    // Right edge of the last label drawn, so labels of crowded bands never overprint
    let mut label_end = f64::NEG_INFINITY;
    for band in placed {
        let x0 = chart.x_of_time(frame, band.first) - half;
        let x1 = chart.x_of_time(frame, band.last) + half;
        if x1 < plot.x || x0 > plot.right() {
            continue;
        }
        p.fill_rect(
            Rect::new(x0, plot.y, x1 - x0, plot.height),
            chart.theme.accent.with_alpha(0.08),
        );
        let width = p.measure_text(&band.label, chart.text_px());
        // A label wider than its band, or one running into the previous label, is left out
        if width + 8.0 > x1 - x0 || x0 + 4.0 < label_end {
            continue;
        }
        label_end = x0 + 4.0 + width + 8.0;
        // At the foot of the pane, so the legend rows at the top never cover it
        p.text(
            &band.label,
            Point::new(x0 + 4.0, plot.bottom() - 4.0),
            TextStyle {
                color: chart.theme.muted,
                size: chart.text_px(),
                align: Align::Left,
                baseline: Baseline::Bottom,
            },
        );
    }
}

#[cfg(test)]
mod tests;
