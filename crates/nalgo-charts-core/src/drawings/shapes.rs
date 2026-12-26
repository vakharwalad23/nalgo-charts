//! Geometry of the plain shapes: boxes, ellipses, triangles, paths, arrow marks and ranges.

use super::geometry::{Ink, Prim, Sketch, measure_label};
use super::tools::head;
use crate::paint::Point;

/// Corners of the polygon that stands for an ellipse.
const ELLIPSE_CORNERS: usize = 64;
/// Cosine and sine of one 64th of a turn.
const ELLIPSE_STEP: (f64, f64) = (0.995_184_726_672_196_9, 0.098_017_140_329_560_6);
/// Distance of a label's middle from the shape it stands over, in pixels.
const PILL_OFF_PX: f64 = 14.0;
/// An up mark from its tip: half of the head's width, the head's height, half of the shaft's
/// width, the full height and the gap to the point it marks.
const MARK_PX: (f64, f64, f64, f64, f64) = (7.0, 8.0, 3.0, 17.0, 4.0);

// Up when the second price is at least the first
pub(super) fn way(s: &Sketch<'_>) -> Ink {
    if s.value(1) < s.value(0) {
        Ink::Down
    } else {
        Ink::Up
    }
}

/// A label centered over the box of `a` and `b`.
pub(super) fn pill_over(out: &mut Vec<Prim>, text: String, a: Point, b: Point, ink: Ink) {
    let at = Point::new((a.x + b.x) / 2.0, a.y.min(b.y) - PILL_OFF_PX);
    out.push(Prim::Pill(text, at, ink));
}

fn outline(out: &mut Vec<Prim>, corners: &[Point]) {
    out.push(Prim::Fill(corners.to_vec()));
    for (i, p) in corners.iter().enumerate() {
        if let Some(q) = corners.get((i + 1) % corners.len()) {
            out.push(Prim::Line(*p, *q));
        }
    }
}

/// A box between two corners.
pub(super) fn rect(out: &mut Vec<Prim>, a: Point, b: Point) {
    outline(out, &[a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)]);
}

/// The ellipse that fills the box between two corners.
pub(super) fn ellipse(out: &mut Vec<Prim>, a: Point, b: Point) {
    let (x, y) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (wide, tall) = ((b.x - a.x) / 2.0, (b.y - a.y) / 2.0);
    let (step_cos, step_sin) = ELLIPSE_STEP;
    let (mut cos, mut sin) = (1.0, 0.0);
    let mut points = Vec::with_capacity(ELLIPSE_CORNERS + 1);
    for _ in 0..ELLIPSE_CORNERS {
        points.push(Point::new(x + wide * cos, y + tall * sin));
        (cos, sin) = (
            cos * step_cos - sin * step_sin,
            cos * step_sin + sin * step_cos,
        );
    }
    out.push(Prim::Fill(points.clone()));
    points.push(Point::new(x + wide, y));
    out.push(Prim::Path(points));
}

/// A triangle, or its first side while it is placed.
pub(super) fn triangle(out: &mut Vec<Prim>, a: Point, b: Point, c: Option<Point>) {
    match c {
        Some(c) => outline(out, &[a, b, c]),
        None => out.push(Prim::Line(a, b)),
    }
}

/// A line through every point with a head at the last.
pub(super) fn path(out: &mut Vec<Prim>, points: &[Point]) {
    out.push(Prim::Path(points.to_vec()));
    if let [.., from, to] = points {
        head(out, *from, *to);
    }
}

/// A solid arrow that points at `a` from below, or from above when it points down.
pub(super) fn mark(out: &mut Vec<Prim>, a: Point, up: bool) {
    let (half, head, shaft, tall, gap) = MARK_PX;
    let way = if up { 1.0 } else { -1.0 };
    let at = |x: f64, y: f64| Point::new(a.x + x, a.y + way * (gap + y));
    let corners = vec![
        at(0.0, 0.0),
        at(half, head),
        at(shaft, head),
        at(shaft, tall),
        at(-shaft, tall),
        at(-shaft, head),
        at(-half, head),
    ];
    out.push(Prim::Mark(corners, if up { Ink::Up } else { Ink::Down }));
}

/// The change between two prices: their lines, an arrow from one to the other and the change.
pub(super) fn price_range(out: &mut Vec<Prim>, s: &Sketch<'_>, a: Point, b: Point) {
    let corners = [a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)];
    out.push(Prim::Fill(corners.to_vec()));
    out.push(Prim::Line(a, Point::new(b.x, a.y)));
    out.push(Prim::Line(Point::new(a.x, b.y), b));
    let x = (a.x + b.x) / 2.0;
    super::tools::arrow(out, Point::new(x, a.y), Point::new(x, b.y));
    // Without the bars, which this tool does not measure
    let label = measure_label(s.value(0), s.value(1), 0, s.decimals);
    let label = label.split(',').next().unwrap_or_default().to_owned();
    pill_over(out, label, a, b, way(s));
}

/// The time between two bars: their lines, an arrow from one to the other and the bars and time.
pub(super) fn date_range(out: &mut Vec<Prim>, s: &Sketch<'_>, a: Point, b: Point) {
    let corners = [a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)];
    out.push(Prim::Fill(corners.to_vec()));
    out.push(Prim::Line(a, Point::new(a.x, b.y)));
    out.push(Prim::Line(Point::new(b.x, a.y), b));
    let y = (a.y + b.y) / 2.0;
    super::tools::arrow(out, Point::new(a.x, y), Point::new(b.x, y));
    let count = s.bars.unsigned_abs();
    let unit = if count == 1 { "bar" } else { "bars" };
    let label = format!("{count} {unit}, {}", span(s.span_ms));
    pill_over(out, label, a, b, Ink::Own);
}

/// A length of time in its two largest units: `3d 4h`, `2h 15m`, `45m`.
pub(super) fn span(ms: i64) -> String {
    let minutes = ms.unsigned_abs() / 60_000;
    let (days, hours, minutes) = (minutes / 1_440, minutes / 60 % 24, minutes % 60);
    match (days, hours, minutes) {
        (0, 0, m) => format!("{m}m"),
        (0, h, 0) => format!("{h}h"),
        (0, h, m) => format!("{h}h {m}m"),
        (d, 0, _) => format!("{d}d"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

#[cfg(test)]
#[path = "shapes_tests.rs"]
mod tests;
