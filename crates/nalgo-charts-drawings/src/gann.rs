//! Gann's fan and box: angles and levels of price against time.

use super::geometry::{Ink, Prim, extend};
use nalgo_charts_core::locale::Numbers;
use nalgo_charts_core::paint::{Align, Point, Rect};

/// Price moved for each unit of time, from the flattest line to the steepest, with their names.
const FAN: [(f64, &str); 9] = [
    (0.125, "1/8"),
    (0.25, "1/4"),
    (1.0 / 3.0, "1/3"),
    (0.5, "1/2"),
    (1.0, "1/1"),
    (2.0, "2/1"),
    (3.0, "3/1"),
    (4.0, "4/1"),
    (8.0, "8/1"),
];
/// Levels of the box along both of its sides.
const BOX: [f64; 7] = [0.0, 0.25, 0.382, 0.5, 0.618, 0.75, 1.0];

/// Nine rays from `a`; the middle one runs through `b`.
pub(super) fn fan(out: &mut Vec<Prim>, a: Point, b: Point, plot: Rect) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx == 0.0 || dy == 0.0 {
        out.push(Prim::Line(a, b));
        return;
    }
    // Where each ray leaves the box of the two points
    let edge = |ratio: f64| {
        if ratio <= 1.0 {
            Point::new(b.x, a.y + dy * ratio)
        } else {
            Point::new(a.x + dx / ratio, b.y)
        }
    };
    // Far past the plot, which clips it, so two rays and the tint between them end alike
    let reach = (plot.width + plot.height) * 2.0;
    let far = |p: Point| {
        let (x, y) = (p.x - a.x, p.y - a.y);
        let long = reach / x.abs().max(y.abs()).max(1e-9);
        Point::new(a.x + x * long, a.y + y * long)
    };
    let mut before = None;
    for (k, (ratio, name)) in FAN.into_iter().enumerate() {
        let through = edge(ratio);
        let end = far(through);
        if let Some(last) = before {
            out.push(Prim::Band(vec![a, last, end], k));
        }
        before = Some(end);
        if let Some((from, to)) = extend(a, through, plot, true) {
            out.push(Prim::Level(from, to, k));
        }
        let align = if dx > 0.0 { Align::Left } else { Align::Right };
        let at = Point::new(through.x + 3.0 * dx.signum(), through.y - 2.0);
        out.push(Prim::Label(name.to_owned(), at, align, Ink::Level(k)));
    }
}

/// Price and time levels across the box between two corners.
pub(super) fn square(out: &mut Vec<Prim>, numbers: &Numbers, a: Point, b: Point) {
    let (left, top) = (a.x.min(b.x), a.y.min(b.y));
    let mut before = None;
    for (k, level) in BOX.into_iter().enumerate() {
        let (x, y) = (a.x + (b.x - a.x) * level, a.y + (b.y - a.y) * level);
        if let Some(last) = before {
            let corners = vec![
                Point::new(a.x, last),
                Point::new(b.x, last),
                Point::new(b.x, y),
                Point::new(a.x, y),
            ];
            out.push(Prim::Band(corners, k));
        }
        before = Some(y);
        out.push(Prim::Level(Point::new(a.x, y), Point::new(b.x, y), k));
        out.push(Prim::Level(Point::new(x, a.y), Point::new(x, b.y), k));
        let name = numbers.shortest(level);
        let (beside, over) = (Point::new(left - 4.0, y + 4.0), Point::new(x, top - 3.0));
        let ink = Ink::Level(k);
        out.push(Prim::Label(name.clone(), beside, Align::Right, ink));
        out.push(Prim::Label(name, over, Align::Center, ink));
    }
}
