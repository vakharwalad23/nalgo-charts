//! Geometry of the position tools, the arrow, the Fibonacci extension and the pitchfork.

use super::geometry::{Ink, OWN_LEVEL, Prim, Sketch, extend, level_label, levels, line};
use nalgo_charts_core::locale::words;
use nalgo_charts_core::number::percent_change;
use nalgo_charts_core::paint::{Point, Rect};

/// Fibonacci extension levels, as ratios of the first leg added to the third point.
pub const FIB_EXTENSION_LEVELS: [f64; 8] = [0.0, 0.382, 0.618, 1.0, 1.272, 1.618, 2.0, 2.618];
/// Length of an arrow head's sides, in pixels.
const ARROW_HEAD_PX: f64 = 10.0;
/// Cosine and sine of the 0.45 radians between an arrow's line and each side of its head.
const ARROW_HEAD_TURN: (f64, f64) = (0.900_447_102_352_676_9, 0.434_965_534_111_230_2);
/// Distance of a label's middle from the edge of its zone, in pixels.
const LABEL_OFF_PX: f64 = 14.0;

fn zone(left: f64, right: f64, y0: f64, y1: f64) -> Vec<Point> {
    vec![
        Point::new(left, y0),
        Point::new(right, y0),
        Point::new(right, y1),
        Point::new(left, y1),
    ]
}

// The label's anchor just outside the edge of a zone from `entry_y` to `edge_y`
fn label_at(x: f64, entry_y: f64, edge_y: f64) -> Point {
    if edge_y <= entry_y {
        Point::new(x, edge_y - LABEL_OFF_PX)
    } else {
        Point::new(x, edge_y + LABEL_OFF_PX)
    }
}

/// A long or short position from its entry `a`, target `b` and stop `c`; a draft without a stop
/// mirrors the target across the entry on the side its tool names.
pub(super) fn position(
    out: &mut Vec<Prim>,
    long: bool,
    (a, b, c): (Point, Point, Option<Point>),
    s: &Sketch<'_>,
) {
    let (values, decimals, locale) = (s.values, s.decimals, s.locale);
    let entry = values.first().copied().unwrap_or(0.0);
    let (b, c, target, stop) = match c {
        Some(c) => (
            b,
            c,
            values.get(1).copied().unwrap_or(entry),
            values.get(2).copied().unwrap_or(entry),
        ),
        None => {
            let (px, reach) = (
                (b.y - a.y).abs(),
                (values.get(1).copied().unwrap_or(entry) - entry).abs(),
            );
            let up = if long { -1.0 } else { 1.0 };
            (
                Point::new(b.x, a.y + up * px),
                Point::new(b.x, a.y - up * px),
                entry - up * reach,
                entry + up * reach,
            )
        }
    };
    let (left, right) = (a.x, b.x);
    out.push(Prim::Zone(zone(left, right, a.y, b.y), true));
    out.push(Prim::Zone(zone(left, right, a.y, c.y), false));
    out.push(Prim::Line(Point::new(left, a.y), Point::new(right, a.y)));
    let mid = (left + right) / 2.0;
    let level = |word, at: f64| {
        let change = percent_change(entry, at).unwrap_or(0.0);
        locale.words.fill(
            word,
            &[
                ("price", &locale.numbers.text(at, decimals)),
                ("change", &locale.percent(change, 2, true)),
            ],
        )
    };
    out.push(Prim::Pill(
        level(words::POSITION_TARGET, target),
        label_at(mid, a.y, b.y),
        Ink::Up,
    ));
    out.push(Prim::Pill(
        level(words::POSITION_STOP, stop),
        label_at(mid, a.y, c.y),
        Ink::Down,
    ));
    let risk = (stop - entry).abs();
    let ratio = if risk > 0.0 {
        locale.numbers.text((target - entry).abs() / risk, 2)
    } else {
        "-".to_owned()
    };
    let ratio = locale.words.fill(words::POSITION_RATIO, &[("n", &ratio)]);
    out.push(Prim::Pill(ratio, Point::new(mid, a.y), Ink::Own));
}

/// A line from `a` with a head at `b`.
pub(super) fn arrow(out: &mut Vec<Prim>, a: Point, b: Point) {
    out.push(Prim::Line(a, b));
    head(out, a, b);
}

/// The head at `b` of a line that comes from `a`.
pub(super) fn head(out: &mut Vec<Prim>, a: Point, b: Point) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
        return;
    }
    // The way back from the tip, turned to each side of the shaft
    let length = (dx * dx + dy * dy).sqrt();
    let (x, y) = (-dx / length, -dy / length);
    let (cos, sin) = ARROW_HEAD_TURN;
    for sin in [-sin, sin] {
        let tip = Point::new(
            b.x + (x * cos - y * sin) * ARROW_HEAD_PX,
            b.y + (x * sin + y * cos) * ARROW_HEAD_PX,
        );
        out.push(Prim::Line(b, tip));
    }
}

/// A trend-based Fibonacci extension: the A-B-C path and levels at C plus the A-B leg times
/// each ratio, from C to the plot's right edge.
pub(super) fn fib_extension(
    out: &mut Vec<Prim>,
    (a, b, c): (Point, Point, Option<Point>),
    s: &Sketch<'_>,
) {
    out.push(Prim::Line(a, b));
    let Some(c) = c else {
        return;
    };
    out.push(Prim::Line(b, c));
    let leg = s.value(1) - s.value(0);
    let rows = FIB_EXTENSION_LEVELS.map(|level| {
        let label = level_label(s.locale, level, s.value(2) + leg * level, s.decimals);
        (c.y + (b.y - a.y) * level, label)
    });
    levels(out, rows, c.x, s.plot.right());
}

/// Andrews' pitchfork: a median from the pivot `a` through the middle of `b` and `c`, parallels
/// through `b` and `c`, all extended to the plot edge, and the line from `b` to `c`.
pub(super) fn pitchfork(out: &mut Vec<Prim>, (a, b, c): (Point, Point, Option<Point>), plot: Rect) {
    let Some(c) = c else {
        out.push(Prim::Line(a, b));
        return;
    };
    let mid = Point::new((b.x + c.x) / 2.0, (b.y + c.y) / 2.0);
    let dir = Point::new(mid.x - a.x, mid.y - a.y);
    line(out, extend(a, mid, plot, true));
    for p in [b, c] {
        line(
            out,
            extend(p, Point::new(p.x + dir.x, p.y + dir.y), plot, true),
        );
    }
    out.push(Prim::Line(b, c));
    let ahead = |p: Point| {
        extend(p, Point::new(p.x + dir.x, p.y + dir.y), plot, true).map_or(p, |(_, end)| end)
    };
    for p in [b, c] {
        // From the median to each side line
        out.push(Prim::Band(vec![mid, ahead(mid), ahead(p), p], OWN_LEVEL));
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
