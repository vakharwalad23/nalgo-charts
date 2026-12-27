//! What a chart needs to know about an indicator before it runs: titles, styles, fixed colors
//! and inputs, stored with each saved version.

use serde::{Deserialize, Serialize};

use crate::compile::color_text;
use crate::ir::{ChartIr, EdgeIr, Ex, InputSpec, MarkerAtIr, Value};
use crate::tree::{LineStyle, MarkerShape, Placement, PlotStyle};

/// A plot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotSummary {
    /// Legend title.
    pub title: String,
    /// How it is drawn.
    pub style: PlotStyle,
    /// Line width in pixels.
    pub width: u32,
    /// `#rrggbb` when the color never changes, the default of the settings dialog.
    pub color: Option<String>,
    /// Decimals in the legend.
    pub precision: Option<u32>,
}

/// A horizontal line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HlineSummary {
    /// Title.
    pub title: String,
    /// Level.
    pub value: f64,
    /// `#rrggbb`.
    pub color: String,
    /// Dash style.
    pub style: LineStyle,
}

/// A fill between two edges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FillSummary {
    /// Title of the plot or line it starts at, when it names one.
    pub from: Option<String>,
    /// Title of the plot or line it ends at, when it names one.
    pub to: Option<String>,
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// A marker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkerSummary {
    /// Text beside it.
    pub text: String,
    /// Shape.
    pub shape: MarkerShape,
    /// `above`, `below` or `value`.
    pub at: String,
}

/// A background tint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackgroundSummary {
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// Everything an indicator draws, in the order of the row a run returns per bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartSummary {
    /// Price pane or a pane of its own.
    pub placement: Placement,
    /// Plots; two numbers each per row (value, color).
    pub plots: Vec<PlotSummary>,
    /// Lines, drawn from these values alone.
    pub hlines: Vec<HlineSummary>,
    /// Fills; three numbers each per row (edge, edge, color).
    pub fills: Vec<FillSummary>,
    /// Markers; two numbers each per row (position or NaN when absent, color).
    pub markers: Vec<MarkerSummary>,
    /// Backgrounds; one number each per row (color or NaN when absent).
    pub backgrounds: Vec<BackgroundSummary>,
    /// Inputs the settings dialog offers.
    pub inputs: Vec<InputSpec>,
}

fn fixed(ex: &Ex) -> Option<String> {
    match ex {
        Ex::Const(Value::Color(c)) => Some(color_text(*c)),
        _ => None,
    }
}

/// The summary of a compiled indicator.
pub fn summary(c: &ChartIr) -> ChartSummary {
    let title = |e: &EdgeIr| match e {
        EdgeIr::Plot(p) => c.plots.get(*p).map(|p| p.title.clone()),
        EdgeIr::Hline(h) => c.hlines.get(*h).map(|h| h.title.clone()),
        EdgeIr::Value(_) => None,
    };
    ChartSummary {
        placement: c.placement,
        plots: c
            .plots
            .iter()
            .map(|p| PlotSummary {
                title: p.title.clone(),
                style: p.style,
                width: p.width,
                color: fixed(&p.color),
                precision: p.precision,
            })
            .collect(),
        hlines: c
            .hlines
            .iter()
            .map(|h| HlineSummary {
                title: h.title.clone(),
                value: h.value,
                color: color_text(h.color),
                style: h.style,
            })
            .collect(),
        fills: c
            .fills
            .iter()
            .map(|f| FillSummary {
                from: title(&f.from),
                to: title(&f.to),
                opacity: f.opacity,
            })
            .collect(),
        markers: c
            .markers
            .iter()
            .map(|m| MarkerSummary {
                text: m.text.clone(),
                shape: m.shape,
                at: match m.at {
                    MarkerAtIr::Above => "above",
                    MarkerAtIr::Below => "below",
                    MarkerAtIr::Value(_) => "value",
                }
                .to_owned(),
            })
            .collect(),
        backgrounds: c
            .backgrounds
            .iter()
            .map(|b| BackgroundSummary { opacity: b.opacity })
            .collect(),
        inputs: c.inputs.clone(),
    }
}
