//! The indicator form: where it draws, and its plot, line, fill, marker and background statements.

use serde::{Deserialize, Serialize};

use super::Expr;
use crate::diag::Span;

/// Which form a script has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "strategy", derive(Default))]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Form {
    /// A strategy that trades.
    #[cfg(feature = "strategy")]
    #[default]
    Strategy,
    /// An indicator drawn on a chart.
    Indicator,
}

impl Form {
    /// Keyword of the first line.
    pub const fn word(self) -> &'static str {
        match self {
            #[cfg(feature = "strategy")]
            Self::Strategy => "strategy",
            Self::Indicator => "indicator",
        }
    }

    /// Whether it is a strategy, the form the stored tree leaves unnamed.
    #[cfg(feature = "strategy")]
    pub fn is_strategy(&self) -> bool {
        *self == Self::Strategy
    }
}

/// Where an indicator draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// On the price pane, over the candles.
    Overlay,
    /// In its own pane below the candles.
    #[default]
    Pane,
}

impl Placement {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Overlay => "overlay",
            Self::Pane => "pane",
        }
    }
}

/// How a plot draws its values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlotStyle {
    /// A line through the values; `na` breaks it.
    #[default]
    Line,
    /// A line that steps at each bar.
    Step,
    /// Thin bars from zero.
    Histogram,
    /// Wide bars from zero.
    Columns,
    /// A dot per value.
    Circles,
    /// A line with the area to zero shaded.
    Area,
    /// A cross per value.
    Crosses,
}

impl PlotStyle {
    /// Every style.
    pub const ALL: [Self; 7] = [
        Self::Line,
        Self::Step,
        Self::Histogram,
        Self::Columns,
        Self::Circles,
        Self::Area,
        Self::Crosses,
    ];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Step => "step",
            Self::Histogram => "histogram",
            Self::Columns => "columns",
            Self::Circles => "circles",
            Self::Area => "area",
            Self::Crosses => "crosses",
        }
    }
}

/// How a horizontal line is dashed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    /// Solid.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

impl LineStyle {
    /// Every style.
    pub const ALL: [Self; 3] = [Self::Solid, Self::Dashed, Self::Dotted];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
        }
    }
}

/// The shape of a marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerShape {
    /// A triangle pointing up.
    #[default]
    TriangleUp,
    /// A triangle pointing down.
    TriangleDown,
    /// A circle.
    Circle,
    /// A square.
    Square,
    /// A cross.
    Cross,
    /// The text alone in a box.
    Label,
}

impl MarkerShape {
    /// Every shape.
    pub const ALL: [Self; 6] = [
        Self::TriangleUp,
        Self::TriangleDown,
        Self::Circle,
        Self::Square,
        Self::Cross,
        Self::Label,
    ];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::TriangleUp => "triangle_up",
            Self::TriangleDown => "triangle_down",
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Cross => "cross",
            Self::Label => "label",
        }
    }
}

/// Where a marker sits on its bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case", deny_unknown_fields)]
pub enum MarkerAt {
    /// Above the bar's high.
    Above,
    /// Below the bar's low.
    Below,
    /// At a value.
    Value {
        /// The value.
        value: Expr,
    },
}

/// `plot EXPR "Title" [color C] [width W] [style S] [precision P]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plot {
    /// Value per bar.
    pub value: Expr,
    /// Title shown in the legend.
    pub title: String,
    /// Fixed or per-bar color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    /// Line width from 1 to 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// How it draws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<PlotStyle>,
    /// Decimals shown; the instrument's when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<u32>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// `hline VALUE "Title" [color C] [style S]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hline {
    /// Level, fixed for the run.
    pub value: Expr,
    /// Title shown in the legend.
    pub title: String,
    /// Fixed color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    /// Dashing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<LineStyle>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// `fill A B [color C] [opacity P]`: the area between two plots or lines, named by title, or
/// between two values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fill {
    /// One edge: a plot or hline title in quotes, or a value.
    pub from: Expr,
    /// The other edge.
    pub to: Expr,
    /// Fixed or per-bar color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    /// Opacity as a percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<Expr>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// `marker COND "Text" [shape S] [at above|below|value EXPR] [color C]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    /// Bars where it shows.
    pub condition: Expr,
    /// Text beside the shape.
    pub text: String,
    /// Shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<MarkerShape>,
    /// Where on the bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<MarkerAt>,
    /// Fixed or per-bar color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// `background COND [color C] [opacity P]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Background {
    /// Bars whose background is shaded.
    pub condition: Expr,
    /// Fixed or per-bar color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    /// Opacity as a percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<Expr>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}
