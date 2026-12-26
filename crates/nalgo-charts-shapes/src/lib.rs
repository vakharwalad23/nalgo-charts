//! Shapes of the app's own, placed by time and price: lines, areas, boxes, circles and labels the
//! chart keeps and draws while the reader pans, and reports by id when one is hovered, pressed or
//! dragged. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_core::json::Json;
//! use nalgo_charts_shapes::{Shape, Shapes, ShapesChart};
//!
//! let mut chart = Chart::new("5m", 300_000).with(Shapes::default());
//! let level = r##"{
//!     "id": "goal", "kind": "line", "color": "#2d7ff9", "drag": "price",
//!     "points": [{"x": 0, "price": 101.5}, {"x": 1, "price": 101.5}]
//! }"##;
//! let shape = Json::parse(level).as_ref().and_then(Shape::from_json);
//! assert!(chart.put_shape(shape.unwrap()));
//! ```

mod draw;
mod event;
mod place;
mod shape;

use std::cell::RefCell;

use nalgo_charts_core::chart::{Chart, Cursor, Frame, Grab, Pointer, Response};
use nalgo_charts_core::paint::{Painter, Point};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};

pub use event::ShapeEvent;
pub use shape::{Across, Anchor, Drag, Kind, MAX_POINTS, Shape, Up};

const ID: &str = "shapes";
/// Most shapes a chart holds.
pub const MAX_SHAPES: usize = 5_000;

// A shape held by a press: where its points were
#[derive(Clone, Debug)]
struct Held {
    id: String,
    grab: Grab,
    from: Vec<Anchor>,
}

/// The shapes plugin.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    // From the back to the front
    list: Vec<Shape>,
    hovered: Option<String>,
    held: Option<Held>,
    // Reused by every shape of every frame, so a pan allocates nothing
    pixels: RefCell<Vec<Point>>,
}

/// What a chart with shapes can do. A chart without the plugin takes none.
pub trait ShapesChart {
    /// Shows these shapes in place of the earlier ones, from the back to the front.
    fn set_shapes(&mut self, shapes: Vec<Shape>);

    /// Adds a shape on top, or changes the one of its id where it lies; false when the chart holds
    /// `MAX_SHAPES` already.
    fn put_shape(&mut self, shape: Shape) -> bool;

    /// Removes a shape; false when there is none of that id.
    fn remove_shape(&mut self, id: &str) -> bool;

    /// The shapes, from the back to the front.
    fn shapes(&self) -> &[Shape];
}

impl ShapesChart for Chart {
    fn set_shapes(&mut self, mut shapes: Vec<Shape>) {
        self.with_plugin(|held: &mut Shapes, chart| {
            chart.touch();
            shapes.truncate(MAX_SHAPES);
            held.list = shapes;
        });
    }

    fn put_shape(&mut self, shape: Shape) -> bool {
        self.with_plugin(|held: &mut Shapes, chart| held.put(chart, shape))
            .unwrap_or(false)
    }

    fn remove_shape(&mut self, id: &str) -> bool {
        self.with_plugin(|held: &mut Shapes, chart| {
            let before = held.list.len();
            held.list.retain(|s| s.id != id);
            chart.touch();
            held.list.len() < before
        })
        .unwrap_or(false)
    }

    fn shapes(&self) -> &[Shape] {
        self.plugin::<Shapes>().map_or(&[], |held| &held.list)
    }
}

impl Shapes {
    fn put(&mut self, chart: &mut Chart, shape: Shape) -> bool {
        let full = self.list.len() >= MAX_SHAPES;
        match self.list.iter_mut().find(|s| s.id == shape.id) {
            Some(old) => *old = shape,
            None if full => return false,
            None => self.list.push(shape),
        }
        chart.touch();
        true
    }

    // Tells the app when the pointer came over another shape or left the last one
    fn hovers(&mut self, chart: &mut Chart, id: Option<&str>) {
        if self.hovered.as_deref() != id {
            self.hovered = id.map(str::to_owned);
            chart.raise(ShapeEvent::Hovered(self.hovered.clone()));
        }
    }

    // Puts a shape dragged halfway back where the press found it
    fn put_back(&mut self, chart: &mut Chart) -> Option<ShapeEvent> {
        let held = self.held.take().filter(|h| h.grab.moved)?;
        let shape = self.list.iter_mut().find(|s| s.id == held.id)?;
        chart.touch();
        shape.points = held.from;
        Some(ShapeEvent::dropped(shape))
    }
}

impl Plugin for Shapes {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        Hooks::POINTER | Hooks::paint(Place::UnderBars) | Hooks::paint(Place::Overlay)
    }

    fn rank(&self) -> u8 {
        rank::SHAPES
    }

    fn marks(&self, _: &Chart) -> bool {
        self.list.iter().any(|s| s.hit)
    }

    fn hover(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        let over = self.shape_at(chart, frame, p.at, p.device);
        let cursor = over.map(Shape::cursor);
        let id = over.map(|s| s.id.clone());
        self.hovers(chart, id.as_deref());
        cursor
    }

    fn leave(&mut self, chart: &mut Chart) {
        self.hovers(chart, None);
    }

    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        let shape = self.shape_at(chart, frame, p.at, p.device)?;
        let mut events = chart.deselect();
        events.push(ShapeEvent::pressed(shape, chart, frame, p.at).into());
        chart.hold(ID, shape.cursor(), shape.drag != Drag::No);
        let held = Held {
            id: shape.id.clone(),
            grab: Grab::new(p),
            from: shape.points.clone(),
        };
        self.held = Some(held);
        Some(Response::all(events))
    }

    fn drag(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Response {
        let Some(held) = &mut self.held else {
            return Response::default();
        };
        let Some(travel) = held.grab.travel(p.at) else {
            return Response::default();
        };
        let shape = self.list.iter_mut().find(|s| s.id == held.id);
        // One that stays put gives the press to the chart, as does one the app took away
        let Some(shape) = shape.filter(|s| s.drag != Drag::No) else {
            let from = held.grab.from;
            self.held = None;
            return chart.pan_from(p, from);
        };
        let by = shape.drag.held_to(travel);
        shape.points.clear();
        let moved = held.from.iter().map(|a| a.moved(chart, frame, by));
        shape.points.extend(moved);
        chart.touch();
        Response::with(ShapeEvent::dragged(shape).into())
    }

    fn release(&mut self, chart: &mut Chart, p: &Pointer, cancelled: bool) -> Response {
        if cancelled {
            let back = self.put_back(chart).map(Into::into);
            return Response::all(back.into_iter().collect());
        }
        let held = self.held.take();
        let shape = held.and_then(|h| Some((self.list.iter().find(|s| s.id == h.id)?, h.grab)));
        let event = shape.map(|(shape, grab)| {
            if grab.moved {
                ShapeEvent::dropped(shape)
            } else {
                ShapeEvent::clicked(shape, chart, &chart.frame(), p.at)
            }
        });
        Response::all(event.map(Into::into).into_iter().collect())
    }

    fn let_go(&mut self, chart: &mut Chart) {
        if let Some(event) = self.put_back(chart) {
            chart.raise(event);
        }
        self.held = None;
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        let below = place == Place::UnderBars;
        // Shapes under the bars change with the base alone
        if below && !frame.layer.base() {
            return;
        }
        let mut pixels = self.pixels.borrow_mut();
        for shape in self.list.iter().filter(|s| s.below == below) {
            shape.pixels(chart, frame, &mut pixels);
            draw::draw(shape, chart, frame, &mut pixels, p);
        }
    }
}

#[cfg(test)]
mod tests;
