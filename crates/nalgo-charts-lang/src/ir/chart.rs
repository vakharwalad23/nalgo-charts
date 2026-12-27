//! What an indicator draws: plots, horizontal lines, fills, markers and backgrounds, and the
//! inputs a chart's settings dialog offers.

use serde::Serialize;

use super::Ex;
use crate::diag::Span;
use crate::tree::{LineStyle, MarkerShape, Placement, PlotStyle};

/// The drawing part of a compiled indicator.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChartIr {
    /// Where it draws.
    pub placement: Placement,
    /// Plots in written order.
    pub plots: Vec<PlotIr>,
    /// Horizontal lines.
    pub hlines: Vec<HlineIr>,
    /// Fills.
    pub fills: Vec<FillIr>,
    /// Markers.
    pub markers: Vec<MarkerIr>,
    /// Backgrounds.
    pub backgrounds: Vec<BackgroundIr>,
    /// Inputs with their bounds, for a settings dialog.
    pub inputs: Vec<InputSpec>,
}

/// A plot.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotIr {
    /// Legend title.
    pub title: String,
    /// Value per bar.
    pub value: Ex,
    /// Colour per bar, `0xRRGGBB`.
    pub color: Ex,
    /// Whether the colour is the same on every bar.
    pub fixed_color: Option<u32>,
    /// Width from 1 to 4.
    pub width: u32,
    /// How it draws.
    pub style: PlotStyle,
    /// Decimals shown; the instrument's when absent.
    pub precision: Option<u32>,
    /// Where it is written.
    pub span: Span,
}

/// A horizontal line at a fixed level.
#[derive(Clone, Debug, PartialEq)]
pub struct HlineIr {
    /// Legend title.
    pub title: String,
    /// Level.
    pub value: f64,
    /// Colour, `0xRRGGBB`.
    pub color: u32,
    /// Dashing.
    pub style: LineStyle,
}

/// One edge of a fill.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeIr {
    /// A plot by index.
    Plot(usize),
    /// A horizontal line by index.
    Hline(usize),
    /// A value per bar.
    Value(Ex),
}

/// The area between two edges.
#[derive(Clone, Debug, PartialEq)]
pub struct FillIr {
    /// One edge.
    pub from: EdgeIr,
    /// The other edge.
    pub to: EdgeIr,
    /// Colour per bar.
    pub color: Ex,
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// Where a marker sits.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkerAtIr {
    /// Above the bar's high.
    Above,
    /// Below the bar's low.
    Below,
    /// At a value per bar.
    Value(Ex),
}

/// A marker on the bars where its condition holds.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerIr {
    /// Text.
    pub text: String,
    /// Condition per bar.
    pub condition: Ex,
    /// Shape.
    pub shape: MarkerShape,
    /// Where on the bar.
    pub at: MarkerAtIr,
    /// Colour per bar.
    pub color: Ex,
}

/// A shaded background on the bars where its condition holds.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundIr {
    /// Condition per bar.
    pub condition: Ex,
    /// Colour per bar.
    pub color: Ex,
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// An input as a settings dialog shows it.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub struct InputSpec {
    /// Name.
    pub name: String,
    /// `number`, `percent`, `bool`, `time`, `duration`, `date`, `text` or `color`.
    pub ty: String,
    /// Default as JSON (percents as written, colours as `#rrggbb`).
    pub default: serde_json::Value,
    /// Lowest allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<serde_json::Value>,
    /// Highest allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<serde_json::Value>,
    /// Step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<serde_json::Value>,
    /// Allowed texts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}
