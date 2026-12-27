//! The chart's toggles: volume, price scale, chart type, magnet and countdown.

use super::{ChartType, Magnet};
use crate::scale::ScaleMode;

/// What the user turned on or off for this chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Settings {
    /// Volume bars under the candles.
    pub volume: bool,
    /// Price axis mapping and labels.
    pub scale: ScaleMode,
    /// How the price series is drawn.
    pub chart_type: ChartType,
    /// Snapping of drawing points and the crosshair to the bar under the pointer.
    pub magnet: Magnet,
    /// Time left in the forming bar under the last price tag, once the host sets the time.
    pub countdown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: true,
            scale: ScaleMode::Linear,
            chart_type: ChartType::Candles,
            magnet: Magnet::Off,
            countdown: true,
        }
    }
}
