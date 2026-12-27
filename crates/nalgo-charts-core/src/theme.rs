//! Chart colors. The client reads its design tokens and hands them over; the defaults match the
//! token fallbacks of the web charts.

use crate::paint::Rgba;

/// Every color the chart draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// Surface behind the chart.
    pub bg: Rgba,
    /// Grid and pane borders.
    pub grid: Rgba,
    /// Main text.
    pub text: Rgba,
    /// Secondary text.
    pub muted: Rgba,
    /// Rising bars.
    pub up: Rgba,
    /// Falling bars.
    pub down: Rgba,
    /// Interactive emphasis: selection, session bands, the position line.
    pub accent: Rgba,
    /// Crosshair.
    pub line: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg: Rgba::rgb(0x12, 0x15, 0x1a),
            grid: Rgba::rgb(0x26, 0x2c, 0x35),
            text: Rgba::rgb(0xe6, 0xe9, 0xee),
            muted: Rgba::rgb(0xa0, 0xa9, 0xb4),
            up: Rgba::rgb(0x2f, 0xbf, 0x71),
            down: Rgba::rgb(0xf0, 0x56, 0x5a),
            accent: Rgba::rgb(0x5b, 0x8d, 0xef),
            line: Rgba::rgb(0x35, 0x3c, 0x47),
        }
    }
}
