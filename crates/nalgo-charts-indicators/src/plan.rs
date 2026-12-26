//! What an indicator draws, told once when it compiles; its rows then carry only numbers.

use nalgo_charts_core::paint::Rgba;

/// How a plot draws its values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotStyle {
    /// A line through the values.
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

/// How a level is dashed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineStyle {
    /// Solid.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

/// The shape of a marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
    /// The text alone.
    Label,
}

/// Where a marker sits on its bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerAt {
    /// Above the high.
    #[default]
    Above,
    /// Below the low.
    Below,
    /// At its value.
    Value,
}

macro_rules! words {
    ($kind:ty, $($word:literal => $value:ident),+ $(,)?) => {
        impl $kind {
            /// The value an engine names by its word; `None` for an unknown word.
            pub fn from_word(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$value),)+
                    _ => None,
                }
            }
        }
    };
}

words!(PlotStyle, "line" => Line, "step" => Step, "histogram" => Histogram,
    "columns" => Columns, "circles" => Circles, "area" => Area, "crosses" => Crosses);
words!(LineStyle, "solid" => Solid, "dashed" => Dashed, "dotted" => Dotted);
words!(MarkerShape, "triangle_up" => TriangleUp, "triangle_down" => TriangleDown,
    "circle" => Circle, "square" => Square, "cross" => Cross, "label" => Label);
words!(MarkerAt, "above" => Above, "below" => Below, "value" => Value);

/// A plot: two numbers per row, its value and color.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plot {
    /// Legend title.
    pub title: String,
    /// How it is drawn.
    pub style: PlotStyle,
    /// Line width in pixels.
    pub width: u32,
    /// Its color when that never changes, which the user may replace.
    pub color: Option<Rgba>,
    /// Decimals in the legend; the instrument's when absent.
    pub precision: Option<u32>,
}

/// A horizontal level, drawn from the plan alone.
#[derive(Clone, Debug, PartialEq)]
pub struct Hline {
    /// Level.
    pub value: f64,
    /// Color.
    pub color: Rgba,
    /// Dash style.
    pub style: LineStyle,
}

/// A fill between two edges: three numbers per row, both edges and the color.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fill {
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// A background tint: one number per row, its color or NaN.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Background {
    /// Opacity from 0 to 1.
    pub opacity: f64,
}

/// A marker: two numbers per row, its position and color.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marker {
    /// Text beside it.
    pub text: String,
    /// Shape.
    pub shape: MarkerShape,
    /// Where it sits.
    pub at: MarkerAt,
}

/// Everything an indicator draws, in the order of the numbers in a row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Whether it draws over the candles rather than in a pane of its own.
    pub overlay: bool,
    /// Plots.
    pub plots: Vec<Plot>,
    /// Levels.
    pub hlines: Vec<Hline>,
    /// Fills.
    pub fills: Vec<Fill>,
    /// Markers.
    pub markers: Vec<Marker>,
    /// Backgrounds.
    pub backgrounds: Vec<Background>,
}

impl Plan {
    /// Numbers per bar in its rows.
    pub fn width(&self) -> usize {
        self.plots.len() * 2
            + self.fills.len() * 3
            + self.markers.len() * 2
            + self.backgrounds.len()
    }
}
