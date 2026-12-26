//! The magnet: drawing points and the crosshair snap to the prices of the bar under the pointer.

use super::{Chart, Frame};
use crate::paint::Point;

/// Whether drawing points and the crosshair snap to the bar under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Magnet {
    /// Prices follow the pointer.
    #[default]
    Off,
    /// Snaps when the nearest price of the bar is within `MAGNET_PX`.
    Weak,
    /// Always snaps to the nearest price of the bar.
    Strong,
}

/// How near, in pixels, a price must be for a weak magnet to snap to it.
pub const MAGNET_PX: f64 = 12.0;

impl Chart {
    /// The price at row `y` over bar `index` on the price pane, snapped by the magnet to the
    /// nearest price the series draws for that bar: open, high, low and close of the bar (the
    /// Heikin Ashi bar for that type), or its close for the line types.
    pub(crate) fn snapped_value(&self, frame: &Frame, index: i64, y: f64) -> f64 {
        let raw = frame.price.value_at(y);
        let reach = match self.settings.magnet {
            Magnet::Off => return raw,
            Magnet::Weak => MAGNET_PX,
            Magnet::Strong => f64::INFINITY,
        };
        let Some(bar) = usize::try_from(index).ok().and_then(|i| self.series_bar(i)) else {
            return raw;
        };
        let prices = if self.settings.chart_type.is_line() {
            [bar.close; 4]
        } else {
            [bar.open, bar.high, bar.low, bar.close]
        };
        prices
            .into_iter()
            .map(|price| (price, (frame.price.y_of(price) - y).abs()))
            .filter(|(_, gap)| *gap <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(raw, |(price, _)| price)
    }

    /// Row the crosshair's price line takes: snapped by the magnet on the price pane, the
    /// pointer's own row elsewhere.
    pub(crate) fn crosshair_row(&self, frame: &Frame, index: i64, at: Point) -> f64 {
        if self.settings.magnet == Magnet::Off || !frame.layout.plot.contains(at) {
            return at.y;
        }
        frame.price.y_of(self.snapped_value(frame, index, at.y))
    }
}

#[cfg(test)]
#[path = "magnet_tests.rs"]
mod tests;
