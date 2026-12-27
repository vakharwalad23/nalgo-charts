//! What a drawing looks like in pixels: lines, fills and labels, used both to draw it and to
//! tell whether a press lands on it.

use super::DrawingTool;
use crate::locale::{Locale, words};
use crate::number::percent_change;
use crate::paint::{Align, Point, Rect, text_width};

/// Fibonacci retracement levels, as the web charts draw them.
pub const FIB_LEVELS: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];

/// Space beside the text of a pill, in pixels.
const PILL_PAD_PX: f64 = 6.0;

/// The color a piece of a drawing takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The drawing's own color.
    Own,
    /// The up color.
    Up,
    /// The down color.
    Down,
    /// The chart's text color.
    Text,
    /// The color of a level by its place, unless the drawing has a color of its own.
    Level(usize),
}

/// The level a band takes when it has the drawing's own color.
pub const OWN_LEVEL: usize = usize::MAX;

/// One piece of a drawing in pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    /// A stroked line.
    Line(Point, Point),
    /// A stroked line in the color of a level.
    Level(Point, Point, usize),
    /// A stroked polyline through every point.
    Path(Vec<Point>),
    /// A filled polygon.
    Fill(Vec<Point>),
    /// A polygon filled in the up colour when true, else the down colour.
    Zone(Vec<Point>, bool),
    /// A polygon tinted in the color of a level; a press goes through it.
    Band(Vec<Point>, usize),
    /// A polygon filled solid.
    Mark(Vec<Point>, Ink),
    /// Text the user wrote: a note, or the label of a line or shape.
    Note(String, Point, Align),
    /// A label standing on its point.
    Label(String, Point, Align, Ink),
    /// A label on a rounded box centered on its point.
    Pill(String, Point, Ink),
}

/// A drawing to turn into pieces.
#[derive(Clone, Copy, Debug)]
pub struct Sketch<'a> {
    /// Tool.
    pub tool: DrawingTool,
    /// The text of a note, or the label of a line or shape.
    pub text: Option<&'a str>,
    /// Its points in pixels; a draft may have fewer than its tool needs.
    pub pixels: &'a [Point],
    /// Their prices.
    pub values: &'a [f64],
    /// Bars from the first point to the last.
    pub bars: i64,
    /// Milliseconds from the first point to the last.
    pub span_ms: i64,
    /// The line an anchored average draws, in pixels.
    pub trail: &'a [Point],
    /// Where the chart draws prices.
    pub plot: Rect,
    /// Decimals of prices.
    pub decimals: usize,
    /// How its labels are written.
    pub locale: &'a Locale,
}

impl Sketch<'_> {
    pub(super) fn value(&self, i: usize) -> f64 {
        self.values.get(i).copied().unwrap_or(0.0)
    }
}

/// "+12.30 (+0.95%)": the change between two prices.
pub(super) fn change_label(locale: &Locale, from: f64, to: f64, decimals: usize) -> String {
    let change = to - from;
    let sign = if change > 0.0 {
        "+"
    } else if change < 0.0 {
        "-"
    } else {
        ""
    };
    let percent = percent_change(from, to).unwrap_or(0.0);
    format!(
        "{sign}{} ({})",
        locale.numbers.text(change.abs(), decimals),
        locale.percent(percent, 2, true)
    )
}

/// "14 bars".
pub(super) fn bars_label(locale: &Locale, bars: i64) -> String {
    let count = bars.unsigned_abs();
    let word = if count == 1 { words::BAR } else { words::BARS };
    locale.words.fill(word, &[("n", &count.to_string())])
}

/// "+12.30 (+0.95%), 14 bars": the change between two prices, as the measure tool labels it.
pub fn measure_label(locale: &Locale, from: f64, to: f64, bars: i64, decimals: usize) -> String {
    let change = change_label(locale, from, to, decimals);
    format!("{change}, {}", bars_label(locale, bars))
}

// A Fibonacci ratio with the price it stands at
pub(super) fn level_label(locale: &Locale, level: f64, value: f64, decimals: usize) -> String {
    let numbers = &locale.numbers;
    format!(
        "{} ({})",
        numbers.shortest(level),
        numbers.text(value, decimals)
    )
}

// The part of the line through `a` and `b` inside `plot`, from `a` onwards when `ray`
pub(super) fn extend(a: Point, b: Point, plot: Rect, ray: bool) -> Option<(Point, Point)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
        return None;
    }
    let mut lo = if ray { 0.0 } else { f64::NEG_INFINITY };
    let mut hi = f64::INFINITY;
    for (p, q) in [
        (-dx, a.x - plot.x),
        (dx, plot.right() - a.x),
        (-dy, a.y - plot.y),
        (dy, plot.bottom() - a.y),
    ] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            lo = lo.max(t);
        } else {
            hi = hi.min(t);
        }
    }
    if lo > hi || !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    let at = |t: f64| Point::new(a.x + dx * t, a.y + dy * t);
    Some((at(lo), at(hi)))
}

pub(super) fn line(out: &mut Vec<Prim>, seg: Option<(Point, Point)>) {
    if let Some((a, b)) = seg {
        out.push(Prim::Line(a, b));
    }
}

fn offset(p: Point, by: Point) -> Point {
    Point::new(p.x + by.x, p.y + by.y)
}

/// The pieces of a drawing. A draft with fewer points than its tool needs draws what it can.
pub fn prims(s: &Sketch<'_>) -> Vec<Prim> {
    let mut out = Vec::new();
    let Some(&a) = s.pixels.first() else {
        return out;
    };
    let plot = s.plot;
    match s.tool {
        DrawingTool::HorizontalStraightLine => {
            out.push(Prim::Line(
                Point::new(plot.x, a.y),
                Point::new(plot.right(), a.y),
            ));
        }
        DrawingTool::VerticalStraightLine => {
            out.push(Prim::Line(
                Point::new(a.x, plot.y),
                Point::new(a.x, plot.bottom()),
            ));
        }
        DrawingTool::Text => {
            out.push(Prim::Note(s.text.unwrap_or("").to_owned(), a, Align::Left));
        }
        DrawingTool::Brush => out.push(Prim::Path(s.pixels.to_vec())),
        DrawingTool::AnchoredVwap => out.push(Prim::Path(s.trail.to_vec())),
        DrawingTool::ArrowUp => super::shapes::mark(&mut out, a, true),
        DrawingTool::ArrowDown => super::shapes::mark(&mut out, a, false),
        DrawingTool::Path => super::shapes::path(&mut out, s.pixels),
        DrawingTool::ElliottImpulse
        | DrawingTool::ElliottCorrection
        | DrawingTool::ElliottTriangle
        | DrawingTool::ElliottDoubleCombo
        | DrawingTool::ElliottTripleCombo => {
            super::elliott::wave(&mut out, s.tool, s.pixels);
        }
        _ => {
            if let Some(&b) = s.pixels.get(1) {
                two_or_three(&mut out, s, a, b, s.pixels.get(2).copied());
            }
        }
    }
    super::caption::caption(&mut out, s);
    out
}

fn two_or_three(out: &mut Vec<Prim>, s: &Sketch<'_>, a: Point, b: Point, c: Option<Point>) {
    let (plot, decimals) = (s.plot, s.decimals);
    match s.tool {
        DrawingTool::Segment => out.push(Prim::Line(a, b)),
        DrawingTool::RayLine => line(out, extend(a, b, plot, true)),
        DrawingTool::StraightLine => line(out, extend(a, b, plot, false)),
        DrawingTool::HorizontalRayLine => {
            let end = if b.x >= a.x { plot.right() } else { plot.x };
            out.push(Prim::Line(a, Point::new(end, a.y)));
        }
        DrawingTool::ParallelStraightLine => {
            let first = extend(a, b, plot, false);
            line(out, first);
            if let Some(c) = c {
                let by = Point::new(
                    c.x - a.x,
                    c.y - a.y - (b.y - a.y) * (c.x - a.x) / nonzero(b.x - a.x),
                );
                let (p, q) = (offset(a, by), offset(b, by));
                line(out, extend(p, q, plot, false));
                between(out, (a, b), p, plot);
            }
        }
        DrawingTool::PriceChannelLine => {
            line(out, extend(a, b, plot, false));
            if let Some(c) = c {
                // The third point sets the channel's half height above and below the middle line
                let on_line = a.y + (b.y - a.y) * (c.x - a.x) / nonzero(b.x - a.x);
                let up = Point::new(0.0, c.y - on_line);
                let down = Point::new(0.0, on_line - c.y);
                let (p, q) = (offset(a, up), offset(b, up));
                let (r, t) = (offset(a, down), offset(b, down));
                line(out, extend(p, q, plot, false));
                line(out, extend(r, t, plot, false));
                between(out, (p, q), r, plot);
            }
        }
        DrawingTool::FibonacciLine => {
            let (va, vb) = (s.value(0), s.value(1));
            let left = a.x.min(b.x);
            let rows = FIB_LEVELS.map(|level| {
                let label = level_label(s.locale, level, vb + (va - vb) * level, decimals);
                (b.y + (a.y - b.y) * level, label)
            });
            levels(out, rows, left, plot.right());
            out.push(Prim::Line(a, b));
        }
        DrawingTool::Rect | DrawingTool::Measure => {
            super::shapes::rect(out, a, b);
            if s.tool == DrawingTool::Measure {
                let label = measure_label(s.locale, s.value(0), s.value(1), s.bars, decimals);
                super::shapes::pill_over(out, label, a, b, super::shapes::way(s));
            }
        }
        DrawingTool::Ellipse => super::shapes::ellipse(out, a, b),
        DrawingTool::Triangle => super::shapes::triangle(out, a, b, c),
        DrawingTool::PriceRange => super::shapes::price_range(out, s, a, b),
        DrawingTool::DateRange => super::shapes::date_range(out, s, a, b),
        DrawingTool::Callout => {
            out.push(Prim::Line(a, b));
            out.push(Prim::Pill(s.text.unwrap_or("").to_owned(), b, Ink::Own));
        }
        DrawingTool::GannFan => super::gann::fan(out, a, b, plot),
        DrawingTool::GannBox => super::gann::square(out, &s.locale.numbers, a, b),
        DrawingTool::LongPosition | DrawingTool::ShortPosition => {
            let long = s.tool == DrawingTool::LongPosition;
            super::tools::position(out, long, (a, b, c), s);
        }
        DrawingTool::Arrow => super::tools::arrow(out, a, b),
        DrawingTool::FibonacciExtension => super::tools::fib_extension(out, (a, b, c), s),
        DrawingTool::AndrewsPitchfork => super::tools::pitchfork(out, (a, b, c), plot),
        DrawingTool::HorizontalStraightLine
        | DrawingTool::VerticalStraightLine
        | DrawingTool::Text
        | DrawingTool::Brush
        | DrawingTool::Path
        | DrawingTool::ArrowUp
        | DrawingTool::ArrowDown
        | DrawingTool::AnchoredVwap
        | DrawingTool::ElliottImpulse
        | DrawingTool::ElliottCorrection
        | DrawingTool::ElliottTriangle
        | DrawingTool::ElliottDoubleCombo
        | DrawingTool::ElliottTripleCombo => {}
    }
}

// Tints the space between two parallel lines from edge to edge of the plot
fn between(out: &mut Vec<Prim>, (a, b): (Point, Point), c: Point, plot: Rect) {
    let wide = b.x - a.x;
    if wide.abs() < 1e-9 {
        return;
    }
    let at = |p: Point, x: f64| Point::new(x, p.y + (b.y - a.y) * (x - p.x) / wide);
    out.push(Prim::Band(
        vec![
            at(a, plot.x),
            at(a, plot.right()),
            at(c, plot.right()),
            at(c, plot.x),
        ],
        OWN_LEVEL,
    ));
}

/// Level lines from `left` to `right` with their labels, and a tint between neighbours.
pub(super) fn levels<const N: usize>(
    out: &mut Vec<Prim>,
    rows: [(f64, String); N],
    left: f64,
    right: f64,
) {
    let mut before = None;
    for (k, (y, label)) in rows.into_iter().enumerate() {
        if let Some(above) = before {
            let corners = vec![
                Point::new(left, above),
                Point::new(right, above),
                Point::new(right, y),
                Point::new(left, y),
            ];
            out.push(Prim::Band(corners, k));
        }
        before = Some(y);
        out.push(Prim::Level(Point::new(left, y), Point::new(right, y), k));
        let at = Point::new(left + 2.0, y - 2.0);
        out.push(Prim::Label(label, at, Align::Left, Ink::Level(k)));
    }
}

fn nonzero(v: f64) -> f64 {
    if v.abs() < 1e-9 { 1e-9 } else { v }
}

/// Distance from a point to a line segment.
pub fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 < 1e-12 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.x + dx * t, a.y + dy * t);
    ((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt()
}

/// Size of a pill for a text: its width and height.
pub(super) fn pill_size(text: &str, text_size: f64) -> (f64, f64) {
    let wide = text_width(text, text_size);
    (wide + 2.0 * PILL_PAD_PX, text_size + 9.0)
}

/// The box of a pill centered on `at`.
pub fn pill_box(text: &str, at: Point, text_size: f64) -> Rect {
    let (w, h) = pill_size(text, text_size);
    Rect::new(at.x - w / 2.0, at.y - h / 2.0, w, h)
}

/// Whether a press at `p` lands on the pieces, within `tolerance` pixels of a line or label, or
/// inside a fill.
pub fn hit(pieces: &[Prim], p: Point, tolerance: f64, text_size: f64) -> bool {
    let label = |text: &str, at: Point, align: Align| {
        let w = text_width(text, text_size);
        let x = match align {
            Align::Left => at.x,
            Align::Center => at.x - w / 2.0,
            Align::Right => at.x - w,
        };
        Rect::new(x, at.y - text_size, w, text_size * 1.6).contains(p)
    };
    pieces.iter().any(|piece| match piece {
        Prim::Line(a, b) | Prim::Level(a, b, _) => distance_to_segment(p, *a, *b) <= tolerance,
        Prim::Path(points) => points
            .windows(2)
            .any(|w| matches!(w, [a, b] if distance_to_segment(p, *a, *b) <= tolerance)),
        Prim::Fill(points) | Prim::Zone(points, _) | Prim::Mark(points, _) => inside(points, p),
        Prim::Band(..) => false,
        Prim::Note(text, at, align) => label(text, *at, *align),
        Prim::Label(text, at, align, _) => label(text, *at, *align),
        Prim::Pill(text, at, _) => pill_box(text, *at, text_size).contains(p),
    })
}

// Even-odd point in polygon
fn inside(points: &[Point], p: Point) -> bool {
    let mut odd = false;
    let n = points.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (points.get(i), points.get((i + n - 1) % n)) else {
            continue;
        };
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod tests;
