//! What the shapes report.

use nalgo_charts_core::chart::{Chart, ChartEvent, Event, Frame};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::Point;

use crate::shape::{Anchor, Shape};

/// Something a reader did with a shape.
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeEvent {
    /// The mouse came over this shape, or over none any more.
    Hovered(Option<String>),
    /// A press landed on a shape.
    Pressed {
        /// Shape id.
        id: String,
        /// Bar time under the pointer in milliseconds.
        time: Option<i64>,
        /// Price under the pointer.
        price: f64,
    },
    /// A press on a shape was released where it landed.
    Clicked {
        /// Shape id.
        id: String,
        /// Bar time under the pointer in milliseconds.
        time: Option<i64>,
        /// Price under the pointer.
        price: f64,
    },
    /// A shape is being dragged; the chart already shows it here.
    Dragged {
        /// Shape id.
        id: String,
        /// Where its points are.
        points: Vec<Anchor>,
    },
    /// A drag ended here, or was taken back to where it began.
    Dropped {
        /// Shape id.
        id: String,
        /// Where its points are.
        points: Vec<Anchor>,
    },
}

// The bar time and the price under a pointer
fn under(chart: &Chart, frame: &Frame, at: Point) -> (Option<i64>, f64) {
    let time = chart.bars().time_at(chart.index_at(frame, at.x).round());
    (time, frame.price.value_at(at.y))
}

impl ShapeEvent {
    pub(crate) fn pressed(shape: &Shape, chart: &Chart, frame: &Frame, at: Point) -> Self {
        let (time, price) = under(chart, frame, at);
        let id = shape.id.clone();
        Self::Pressed { id, time, price }
    }

    pub(crate) fn clicked(shape: &Shape, chart: &Chart, frame: &Frame, at: Point) -> Self {
        let (time, price) = under(chart, frame, at);
        let id = shape.id.clone();
        Self::Clicked { id, time, price }
    }

    pub(crate) fn dragged(shape: &Shape) -> Self {
        let (id, points) = (shape.id.clone(), shape.points.clone());
        Self::Dragged { id, points }
    }

    pub(crate) fn dropped(shape: &Shape) -> Self {
        let (id, points) = (shape.id.clone(), shape.points.clone());
        Self::Dropped { id, points }
    }
}

impl From<ShapeEvent> for ChartEvent {
    fn from(event: ShapeEvent) -> Self {
        Self::plugin(event)
    }
}

impl Event for ShapeEvent {
    fn plugin(&self) -> &'static str {
        crate::ID
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Hovered(_) => "hover",
            Self::Pressed { .. } => "press",
            Self::Clicked { .. } => "click",
            Self::Dragged { .. } => "drag",
            Self::Dropped { .. } => "drop",
        }
    }

    fn data(&self) -> Json {
        match self {
            Self::Hovered(id) => Json::object([("id", id.clone().into())]),
            Self::Pressed { id, time, price } | Self::Clicked { id, time, price } => {
                Json::object([
                    ("id", id.as_str().into()),
                    ("time", time.map_or(Json::Null, |t| Json::Number(t as f64))),
                    ("price", Json::Number(*price)),
                ])
            }
            Self::Dragged { id, points } | Self::Dropped { id, points } => Json::object([
                ("id", id.as_str().into()),
                (
                    "points",
                    Json::List(points.iter().map(Json::from).collect()),
                ),
            ]),
        }
    }
}
