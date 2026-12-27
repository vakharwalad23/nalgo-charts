//! The drawing tools: their stored names, how many points each takes and how they are placed.

use super::{DrawingPoint, MAX_BRUSH_POINTS, MAX_PATH_POINTS};

/// A drawing tool, named as the web charts store it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawingTool {
    /// Trend line between two points.
    Segment,
    /// Ray from the first point through the second.
    RayLine,
    /// Line through two points, extended both ways.
    StraightLine,
    /// Horizontal line across the chart.
    HorizontalStraightLine,
    /// Horizontal ray from the first point towards the second.
    HorizontalRayLine,
    /// Vertical line.
    VerticalStraightLine,
    /// Line through two points and its parallel through a third.
    ParallelStraightLine,
    /// Line through two points with parallels at the third point's distance on both sides.
    PriceChannelLine,
    /// Fibonacci retracement between two prices.
    FibonacciLine,
    /// Rectangle between two corners.
    Rect,
    /// Text note at a point.
    Text,
    /// Price and bar distance between two points.
    Measure,
    /// Long position: entry, target above and stop below, with reward to risk.
    LongPosition,
    /// Short position: entry, target below and stop above, with reward to risk.
    ShortPosition,
    /// Line with an arrow head at the second point.
    Arrow,
    /// Trend-based Fibonacci extension from three points.
    FibonacciExtension,
    /// Andrews' pitchfork from a pivot and two swing points.
    AndrewsPitchfork,
    /// Free-hand path drawn with one drag.
    Brush,
    /// Ellipse in the box of its corners.
    Ellipse,
    /// Triangle through three points.
    Triangle,
    /// Line through each point pressed, with an arrow head at its end.
    Path,
    /// Up marker under its point.
    ArrowUp,
    /// Down marker over its point.
    ArrowDown,
    /// Price change between two points.
    PriceRange,
    /// Bars and time between two points.
    DateRange,
    /// Text in a box with a line to its first point.
    Callout,
    /// Volume weighted average price from its bar on.
    AnchoredVwap,
    /// Gann fan of nine lines from the first point.
    GannFan,
    /// Gann box of price and time levels between two corners.
    GannBox,
    /// Elliott impulse wave, 0 to 5.
    ElliottImpulse,
    /// Elliott correction wave, 0 and A to C.
    ElliottCorrection,
    /// Elliott triangle wave, 0 and A to E.
    ElliottTriangle,
    /// Elliott double combo wave, 0 and W to Y.
    ElliottDoubleCombo,
    /// Elliott triple combo wave, 0 and W to Z.
    ElliottTripleCombo,
}

impl DrawingTool {
    /// Every tool in rail order.
    pub const ALL: [Self; 34] = [
        Self::Segment,
        Self::RayLine,
        Self::StraightLine,
        Self::HorizontalStraightLine,
        Self::HorizontalRayLine,
        Self::VerticalStraightLine,
        Self::ParallelStraightLine,
        Self::PriceChannelLine,
        Self::FibonacciLine,
        Self::Rect,
        Self::Text,
        Self::Measure,
        Self::LongPosition,
        Self::ShortPosition,
        Self::Arrow,
        Self::FibonacciExtension,
        Self::AndrewsPitchfork,
        Self::Brush,
        Self::Ellipse,
        Self::Triangle,
        Self::Path,
        Self::ArrowUp,
        Self::ArrowDown,
        Self::PriceRange,
        Self::DateRange,
        Self::Callout,
        Self::AnchoredVwap,
        Self::GannFan,
        Self::GannBox,
        Self::ElliottImpulse,
        Self::ElliottCorrection,
        Self::ElliottTriangle,
        Self::ElliottDoubleCombo,
        Self::ElliottTripleCombo,
    ];

    /// The tool stored under `name` (`segment`, `longPosition`), or `None` when unknown.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// The name the tool is stored under.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Segment => "segment",
            Self::RayLine => "rayLine",
            Self::StraightLine => "straightLine",
            Self::HorizontalStraightLine => "horizontalStraightLine",
            Self::HorizontalRayLine => "horizontalRayLine",
            Self::VerticalStraightLine => "verticalStraightLine",
            Self::ParallelStraightLine => "parallelStraightLine",
            Self::PriceChannelLine => "priceChannelLine",
            Self::FibonacciLine => "fibonacciLine",
            Self::Rect => "rect",
            Self::Text => "text",
            Self::Measure => "measure",
            Self::LongPosition => "longPosition",
            Self::ShortPosition => "shortPosition",
            Self::Arrow => "arrow",
            Self::FibonacciExtension => "fibonacciExtension",
            Self::AndrewsPitchfork => "andrewsPitchfork",
            Self::Brush => "brush",
            Self::Ellipse => "ellipse",
            Self::Triangle => "triangle",
            Self::Path => "path",
            Self::ArrowUp => "arrowUp",
            Self::ArrowDown => "arrowDown",
            Self::PriceRange => "priceRange",
            Self::DateRange => "dateRange",
            Self::Callout => "callout",
            Self::AnchoredVwap => "anchoredVwap",
            Self::GannFan => "gannFan",
            Self::GannBox => "gannBox",
            Self::ElliottImpulse => "elliottImpulse",
            Self::ElliottCorrection => "elliottCorrection",
            Self::ElliottTriangle => "elliottTriangle",
            Self::ElliottDoubleCombo => "elliottDoubleCombo",
            Self::ElliottTripleCombo => "elliottTripleCombo",
        }
    }

    /// Fewest and most points a stored drawing of the tool has; only the brush and the path vary.
    pub const fn point_range(self) -> (usize, usize) {
        match self {
            Self::Brush => (2, MAX_BRUSH_POINTS),
            Self::Path => (2, MAX_PATH_POINTS),
            _ => (self.points(), self.points()),
        }
    }

    /// Points a stored drawing of the tool has; the fewest for the brush and the path.
    pub const fn points(self) -> usize {
        match self {
            Self::HorizontalStraightLine
            | Self::VerticalStraightLine
            | Self::Text
            | Self::ArrowUp
            | Self::ArrowDown
            | Self::AnchoredVwap => 1,
            Self::ParallelStraightLine
            | Self::PriceChannelLine
            | Self::LongPosition
            | Self::ShortPosition
            | Self::FibonacciExtension
            | Self::AndrewsPitchfork
            | Self::Triangle => 3,
            Self::Segment
            | Self::RayLine
            | Self::StraightLine
            | Self::HorizontalRayLine
            | Self::FibonacciLine
            | Self::Rect
            | Self::Measure
            | Self::Arrow
            | Self::Brush
            | Self::Ellipse
            | Self::Path
            | Self::PriceRange
            | Self::DateRange
            | Self::Callout
            | Self::GannFan
            | Self::GannBox => 2,
            Self::ElliottCorrection | Self::ElliottDoubleCombo => 4,
            Self::ElliottImpulse | Self::ElliottTriangle | Self::ElliottTripleCombo => 6,
        }
    }

    /// Whether the tool is text of the user's, so it cannot be without one.
    pub const fn has_text(self) -> bool {
        matches!(self, Self::Text | Self::Callout)
    }

    /// Whether the user may put a label on it: lines and shapes that write no text of their own,
    /// and a retracement, whose levels write only prices.
    pub const fn takes_label(self) -> bool {
        matches!(
            self,
            Self::Segment
                | Self::RayLine
                | Self::StraightLine
                | Self::HorizontalStraightLine
                | Self::HorizontalRayLine
                | Self::VerticalStraightLine
                | Self::ParallelStraightLine
                | Self::PriceChannelLine
                | Self::FibonacciLine
                | Self::Rect
                | Self::Arrow
                | Self::Ellipse
                | Self::Triangle
        )
    }

    /// Presses that place the tool; `complete` derives the rest of its points. A path takes as
    /// many as it is given until it is finished.
    pub const fn place_points(self) -> usize {
        match self {
            Self::LongPosition | Self::ShortPosition => 2,
            Self::Path => MAX_PATH_POINTS,
            _ => self.points(),
        }
    }

    /// The stored points from the placed ones: a position's stop mirrors its target across the
    /// entry, below it for a long and above it for a short, and the target takes the side its
    /// tool names.
    pub fn complete(self, mut points: Vec<DrawingPoint>) -> Vec<DrawingPoint> {
        let long = match self {
            Self::LongPosition => true,
            Self::ShortPosition => false,
            _ => return points,
        };
        if let [entry, corner] = points.as_slice() {
            let (entry, corner) = (*entry, *corner);
            let reach = (corner.value - entry.value).abs();
            let (target, stop) = if long {
                (entry.value + reach, entry.value - reach)
            } else {
                (entry.value - reach, entry.value + reach)
            };
            points = vec![
                entry,
                DrawingPoint {
                    timestamp: corner.timestamp,
                    value: target,
                },
                DrawingPoint {
                    timestamp: corner.timestamp,
                    value: stop,
                },
            ];
        }
        points
    }
}
