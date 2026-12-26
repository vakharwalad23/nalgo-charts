//! Where the label of a line or a shape stands.

use super::geometry::{Prim, Sketch, extend};
use super::tool::DrawingTool;
use nalgo_charts_core::number::within;
use nalgo_charts_core::paint::{Align, Point, Rect};

/// Gap between a label and the line under it, in pixels.
const LIFT_PX: f64 = 4.0;
/// Gap between a label and the edges of the plot, in pixels.
const INSET_PX: f64 = 6.0;
/// Height kept for a label under the top edge, in pixels.
const ROOM_PX: f64 = 18.0;

/// Adds the label a drawing carries; nothing without one or before its points are placed.
pub(super) fn caption(out: &mut Vec<Prim>, s: &Sketch<'_>) {
    let Some(text) = s.text.filter(|t| s.tool.takes_label() && !t.is_empty()) else {
        return;
    };
    if let Some((at, align)) = place(s) {
        out.push(Prim::Note(text.to_owned(), at, align));
    }
}

fn place(s: &Sketch<'_>) -> Option<(Point, Align)> {
    let plot = s.plot;
    let a = *s.pixels.first()?;
    if s.tool == DrawingTool::HorizontalStraightLine {
        return above(Point::new(plot.x, a.y), Point::new(plot.right(), a.y), plot);
    }
    if s.tool == DrawingTool::VerticalStraightLine {
        let at = Point::new(a.x + LIFT_PX, plot.bottom() - INSET_PX);
        return Some((at, Align::Left));
    }
    let b = *s.pixels.get(1)?;
    match s.tool {
        DrawingTool::HorizontalRayLine => {
            let end = if b.x >= a.x { plot.right() } else { plot.x };
            above(a, Point::new(end, a.y), plot)
        }
        DrawingTool::Segment | DrawingTool::Arrow => above(a, b, plot),
        DrawingTool::RayLine => between(a, b, plot, true),
        DrawingTool::StraightLine
        | DrawingTool::ParallelStraightLine
        | DrawingTool::PriceChannelLine => between(a, b, plot, false),
        DrawingTool::FibonacciLine => Some(over_levels(a.x.min(b.x), a.y.min(b.y), plot)),
        _ => {
            let (left, top) = s
                .pixels
                .iter()
                .fold((a.x, a.y), |(x, y), p| (x.min(p.x), y.min(p.y)));
            let at = Point::new(left.max(plot.x + INSET_PX), under_top(top, plot));
            Some((at, Align::Left))
        }
    }
}

fn under_top(y: f64, plot: Rect) -> f64 {
    (y - LIFT_PX).max(plot.y + ROOM_PX)
}

// The top level writes its price at its left end, so the label stands a row higher
fn over_levels(left: f64, top: f64, plot: Rect) -> (Point, Align) {
    let row = top - LIFT_PX - ROOM_PX;
    if row >= plot.y + ROOM_PX {
        (Point::new(left.max(plot.x + INSET_PX), row), Align::Left)
    } else {
        let right = Point::new(plot.right() - INSET_PX, under_top(top, plot));
        (right, Align::Right)
    }
}

// Between the two points while they show, where the user drew, else along the rest of the line
fn between(a: Point, b: Point, plot: Rect, ray: bool) -> Option<(Point, Align)> {
    above(a, b, plot).or_else(|| {
        let (p, q) = extend(a, b, plot, ray)?;
        above(p, q, plot)
    })
}

// On the higher end on screen and towards the lower one, so the line runs away under its label. A
// level is labelled at its left end: a side panel often covers the right one
fn above(a: Point, b: Point, plot: Rect) -> Option<(Point, Align)> {
    let (p, q) = visible(a, b, plot)?;
    let (left, right) = if p.x <= q.x { (p, q) } else { (q, p) };
    let on_right = right.y < left.y;
    let (end, align) = if on_right {
        (right, Align::Right)
    } else {
        (left, Align::Left)
    };
    let first = plot.x + INSET_PX;
    let x = within(end.x, first, (plot.right() - INSET_PX).max(first));
    Some((Point::new(x, under_top(end.y, plot)), align))
}

// The part of a segment inside the plot
fn visible(a: Point, b: Point, plot: Rect) -> Option<(Point, Point)> {
    if plot.contains(a) && plot.contains(b) {
        return Some((a, b));
    }
    let (p, q) = extend(a, b, plot, true)?;
    let far = if a.distance(q) > a.distance(b) { b } else { q };
    // Both ends past the same edge leave nothing between them
    (a.distance(p) <= a.distance(b)).then_some((p, far))
}

#[cfg(test)]
#[path = "caption_tests.rs"]
mod tests;
