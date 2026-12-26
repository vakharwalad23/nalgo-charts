//! The chart's toggles: volume, bands, click trading, price scale, chart type, magnet, countdown
//! volume profile and fitting trade lines.

use super::{ChartType, Magnet};
use crate::scale::ScaleMode;
use crate::trading::Side;

/// What the user turned on or off for this chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Settings {
    /// Volume bars under the candles.
    pub volume: bool,
    /// Session bands.
    pub bands: bool,
    /// A click on the price pane asks to trade at that price on this side.
    pub click_trade: Option<Side>,
    /// Price axis mapping and labels.
    pub scale: ScaleMode,
    /// How the price series is drawn.
    pub chart_type: ChartType,
    /// Snapping of drawing points and the crosshair to the bar under the pointer.
    pub magnet: Magnet,
    /// Time left in the forming bar under the last price tag, once the host sets the time.
    pub countdown: bool,
    /// Rows of the visible range volume profile; 0 hides it.
    pub volume_profile: u16,
    /// The automatic price scale keeps every trade line in view.
    pub fit_lines: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: true,
            bands: true,
            click_trade: None,
            scale: ScaleMode::Linear,
            chart_type: ChartType::Candles,
            magnet: Magnet::Off,
            countdown: true,
            volume_profile: 0,
            fit_lines: true,
        }
    }
}
