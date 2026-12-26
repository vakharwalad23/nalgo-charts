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
    NalgoRect,
    /// Text note at a point.
    NalgoText,
    /// Price and bar distance between two points.
    NalgoMeasure,
    /// Long position: entry, target above and stop below, with reward to risk.
    NalgoLongPosition,
    /// Short position: entry, target below and stop above, with reward to risk.
    NalgoShortPosition,
    /// Line with an arrow head at the second point.
    NalgoArrow,
    /// Trend-based Fibonacci extension from three points.
    FibonacciExtension,
    /// Andrews' pitchfork from a pivot and two swing points.
    AndrewsPitchfork,
    /// Free-hand path drawn with one drag.
    NalgoBrush,
    /// Ellipse in the box of its corners.
    NalgoEllipse,
    /// Triangle through three points.
    NalgoTriangle,
    /// Line through each point pressed, with an arrow head at its end.
    NalgoPath,
    /// Up marker under its point.
    NalgoArrowUp,
    /// Down marker over its point.
    NalgoArrowDown,
    /// Price change between two points.
    NalgoPriceRange,
    /// Bars and time between two points.
    NalgoDateRange,
    /// Text in a box with a line to its first point.
    NalgoCallout,
    /// Volume weighted average price from its bar on.
    NalgoAnchoredVwap,
    /// Gann fan of nine lines from the first point.
    NalgoGannFan,
    /// Gann box of price and time levels between two corners.
    NalgoGannBox,
    /// Elliott impulse wave, 0 to 5.
    NalgoElliottImpulse,
    /// Elliott correction wave, 0 and A to C.
    NalgoElliottCorrection,
    /// Elliott triangle wave, 0 and A to E.
    NalgoElliottTriangle,
    /// Elliott double combo wave, 0 and W to Y.
    NalgoElliottDoubleCombo,
    /// Elliott triple combo wave, 0 and W to Z.
    NalgoElliottTripleCombo,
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
        Self::NalgoRect,
        Self::NalgoText,
        Self::NalgoMeasure,
        Self::NalgoLongPosition,
        Self::NalgoShortPosition,
        Self::NalgoArrow,
        Self::FibonacciExtension,
        Self::AndrewsPitchfork,
        Self::NalgoBrush,
        Self::NalgoEllipse,
        Self::NalgoTriangle,
        Self::NalgoPath,
        Self::NalgoArrowUp,
        Self::NalgoArrowDown,
        Self::NalgoPriceRange,
        Self::NalgoDateRange,
        Self::NalgoCallout,
        Self::NalgoAnchoredVwap,
        Self::NalgoGannFan,
        Self::NalgoGannBox,
        Self::NalgoElliottImpulse,
        Self::NalgoElliottCorrection,
        Self::NalgoElliottTriangle,
        Self::NalgoElliottDoubleCombo,
        Self::NalgoElliottTripleCombo,
    ];

    /// The tool stored under `name` (`segment`, `nalgoLongPosition`), or `None` when unknown.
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
            Self::NalgoRect => "nalgoRect",
            Self::NalgoText => "nalgoText",
            Self::NalgoMeasure => "nalgoMeasure",
            Self::NalgoLongPosition => "nalgoLongPosition",
            Self::NalgoShortPosition => "nalgoShortPosition",
            Self::NalgoArrow => "nalgoArrow",
            Self::FibonacciExtension => "fibonacciExtension",
            Self::AndrewsPitchfork => "andrewsPitchfork",
            Self::NalgoBrush => "nalgoBrush",
            Self::NalgoEllipse => "nalgoEllipse",
            Self::NalgoTriangle => "nalgoTriangle",
            Self::NalgoPath => "nalgoPath",
            Self::NalgoArrowUp => "nalgoArrowUp",
            Self::NalgoArrowDown => "nalgoArrowDown",
            Self::NalgoPriceRange => "nalgoPriceRange",
            Self::NalgoDateRange => "nalgoDateRange",
            Self::NalgoCallout => "nalgoCallout",
            Self::NalgoAnchoredVwap => "nalgoAnchoredVwap",
            Self::NalgoGannFan => "nalgoGannFan",
            Self::NalgoGannBox => "nalgoGannBox",
            Self::NalgoElliottImpulse => "nalgoElliottImpulse",
            Self::NalgoElliottCorrection => "nalgoElliottCorrection",
            Self::NalgoElliottTriangle => "nalgoElliottTriangle",
            Self::NalgoElliottDoubleCombo => "nalgoElliottDoubleCombo",
            Self::NalgoElliottTripleCombo => "nalgoElliottTripleCombo",
        }
    }

    /// Fewest and most points a stored drawing of the tool has; only the brush and the path vary.
    pub const fn point_range(self) -> (usize, usize) {
        match self {
            Self::NalgoBrush => (2, MAX_BRUSH_POINTS),
            Self::NalgoPath => (2, MAX_PATH_POINTS),
            _ => (self.points(), self.points()),
        }
    }

    /// Points a stored drawing of the tool has; the fewest for the brush and the path.
    pub const fn points(self) -> usize {
        match self {
            Self::HorizontalStraightLine
            | Self::VerticalStraightLine
            | Self::NalgoText
            | Self::NalgoArrowUp
            | Self::NalgoArrowDown
            | Self::NalgoAnchoredVwap => 1,
            Self::ParallelStraightLine
            | Self::PriceChannelLine
            | Self::NalgoLongPosition
            | Self::NalgoShortPosition
            | Self::FibonacciExtension
            | Self::AndrewsPitchfork
            | Self::NalgoTriangle => 3,
            Self::Segment
            | Self::RayLine
            | Self::StraightLine
            | Self::HorizontalRayLine
            | Self::FibonacciLine
            | Self::NalgoRect
            | Self::NalgoMeasure
            | Self::NalgoArrow
            | Self::NalgoBrush
            | Self::NalgoEllipse
            | Self::NalgoPath
            | Self::NalgoPriceRange
            | Self::NalgoDateRange
            | Self::NalgoCallout
            | Self::NalgoGannFan
            | Self::NalgoGannBox => 2,
            Self::NalgoElliottCorrection | Self::NalgoElliottDoubleCombo => 4,
            Self::NalgoElliottImpulse
            | Self::NalgoElliottTriangle
            | Self::NalgoElliottTripleCombo => 6,
        }
    }

    /// Whether the tool is text of the user's, so it cannot be without one.
    pub const fn has_text(self) -> bool {
        matches!(self, Self::NalgoText | Self::NalgoCallout)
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
                | Self::NalgoRect
                | Self::NalgoArrow
                | Self::NalgoEllipse
                | Self::NalgoTriangle
        )
    }

    /// Presses that place the tool; `complete` derives the rest of its points. A path takes as
    /// many as it is given until it is finished.
    pub const fn place_points(self) -> usize {
        match self {
            Self::NalgoLongPosition | Self::NalgoShortPosition => 2,
            Self::NalgoPath => MAX_PATH_POINTS,
            _ => self.points(),
        }
    }

    /// The stored points from the placed ones: a position's stop mirrors its target across the
    /// entry, below it for a long and above it for a short, and the target takes the side its
    /// tool names.
    pub fn complete(self, mut points: Vec<DrawingPoint>) -> Vec<DrawingPoint> {
        let long = match self {
            Self::NalgoLongPosition => true,
            Self::NalgoShortPosition => false,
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
