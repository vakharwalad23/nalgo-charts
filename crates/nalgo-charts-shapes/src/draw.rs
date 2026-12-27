//! How shapes are painted.

use nalgo_charts_core::chart::{Chart, Frame, ink_on, outline};
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rect, Stroke, TextStyle, rounded};

use crate::shape::{Kind, Shape};

/// Corners of the outline of a circle, and the turn from one to the next as cosine and sine.
const CIRCLE_CORNERS: usize = 48;
const TURN: (f64, f64) = (0.991_444_861_373_810_4, 0.130_526_192_220_051_57);

/// Paints a shape whose points are at `points`, which it may add to.
pub(crate) fn draw(
    shape: &Shape,
    chart: &Chart,
    frame: &Frame,
    points: &mut Vec<Point>,
    p: &mut dyn Painter,
) {
    let area = shape.covers(chart, points);
    let (plot, w) = (frame.layout.plot, shape.width);
    let shown = area.right() + w >= plot.x
        && area.x - w <= plot.right()
        && area.bottom() + w >= plot.y
        && area.y - w <= plot.bottom();
    if !shown {
        return;
    }
    if let Some(fill) = shape.fill {
        match shape.kind {
            Kind::Line => {}
            Kind::Area => p.fill_path(points, fill),
            Kind::Circle => p.fill_circle(points[0], shape.radius, fill),
            Kind::Rect | Kind::Label if shape.radius > 0.0 => {
                p.fill_round_rect(area, shape.radius, fill);
            }
            Kind::Rect | Kind::Label => p.fill_rect(area, fill),
        }
    }
    // A shape without any color still shows; a label shows by its text
    let plain = shape.fill.is_none() && shape.kind != Kind::Label;
    if let Some(color) = shape.color.or(plain.then_some(chart.theme.accent)) {
        let stroke = Stroke {
            color,
            width: w,
            dash: shape.dash,
        };
        trace(shape, area, points);
        p.stroke_path(points, stroke);
    }
    if let Some(text) = shape.text.as_deref() {
        write(shape, text, chart, area, p);
    }
}

// Turns the points into the outline to stroke
fn trace(shape: &Shape, area: Rect, points: &mut Vec<Point>) {
    match shape.kind {
        Kind::Line => return,
        Kind::Area => {}
        Kind::Rect | Kind::Label => {
            points.clear();
            if shape.radius <= 0.0 {
                points.extend(outline(area.x, area.y, area.width, area.height));
                return;
            }
            points.extend(rounded(area, shape.radius));
        }
        Kind::Circle => {
            let center = points[0];
            let (mut x, mut y) = (shape.radius, 0.0);
            points.clear();
            for _ in 0..CIRCLE_CORNERS {
                points.push(Point::new(center.x + x, center.y + y));
                (x, y) = (x * TURN.0 - y * TURN.1, x * TURN.1 + y * TURN.0);
            }
        }
    }
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
}

fn write(shape: &Shape, text: &str, chart: &Chart, area: Rect, p: &mut dyn Painter) {
    if matches!(shape.kind, Kind::Line | Kind::Area) {
        return;
    }
    let ink = shape.fill.map_or(chart.theme.text, ink_on);
    let style = TextStyle {
        color: shape.text_color.unwrap_or(ink),
        size: shape.text_px(chart),
        align: Align::Center,
        baseline: Baseline::Middle,
    };
    let middle = Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0);
    p.text(text, middle, style);
}
