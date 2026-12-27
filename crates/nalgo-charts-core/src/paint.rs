//! The drawing seam: everything the chart draws goes through `Painter`, so a Canvas 2D context,
//! a GPU surface or a test recorder can stand behind it.

use std::fmt;

/// A point in pixels from the top left of the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Pixels from the left edge.
    pub x: f64,
    /// Pixels from the top edge.
    pub y: f64,
}

impl Point {
    /// A point.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Pixels to another point.
    pub fn distance(self, to: Self) -> f64 {
        let (dx, dy) = (to.x - self.x, to.y - self.y);
        // A square root is one instruction in WebAssembly, where hypot brings in a wide multiply
        (dx * dx + dy * dy).sqrt()
    }
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl Rect {
    /// A rectangle.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Right edge.
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// Bottom edge.
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// Whether a point lies inside, edges included.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
}

/// An sRGB color with alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha, 255 opaque.
    pub a: u8,
}

impl Rgba {
    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// A color from `#rrggbb` or `#rrggbbaa`; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        let byte = |i: usize| {
            hex.get(i..i + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        };
        match hex.len() {
            6 => Some(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Self {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: byte(6)?,
            }),
            _ => None,
        }
    }

    /// A color from the number an indicator row carries (`0xrrggbb`); `None` for NaN or below 0.
    pub fn from_row(n: f64) -> Option<Self> {
        if n.is_nan() || n < 0.0 {
            return None;
        }
        // The row holds the color as a whole number; the low 24 bits are the color. The cast
        // truncates toward zero, so no separate `trunc` is needed
        let v = (n as u64) & 0x00ff_ffff;
        let [_, r, g, b] = u32::try_from(v).ok()?.to_be_bytes();
        Some(Self::rgb(r, g, b))
    }

    /// The same color at an opacity from 0 to 1.
    pub fn with_alpha(self, alpha: f64) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self { a, ..self }
    }
}

impl fmt::Display for Rgba {
    /// `#rrggbb` when opaque, `#rrggbbaa` otherwise, which Canvas 2D and CSS both read.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            write!(
                f,
                "#{:02x}{:02x}{:02x}{:02x}",
                self.r, self.g, self.b, self.a
            )
        }
    }
}

/// How a line is dashed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    /// Unbroken.
    #[default]
    Solid,
    /// 6 on, 4 off.
    Dashed,
    /// 2 on, 3 off.
    Dotted,
}

impl Dash {
    /// The dash named `solid`, `dashed` or `dotted`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "solid" => Some(Self::Solid),
            "dashed" => Some(Self::Dashed),
            "dotted" => Some(Self::Dotted),
            _ => None,
        }
    }

    /// The name `from_name` reads.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
        }
    }

    /// The on and off lengths in pixels, empty when solid.
    pub const fn pattern(self) -> &'static [f64] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[6.0, 4.0],
            Self::Dotted => &[2.0, 3.0],
        }
    }
}

/// How a line is stroked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Color.
    pub color: Rgba,
    /// Width in pixels.
    pub width: f64,
    /// Dash.
    pub dash: Dash,
}

impl Stroke {
    /// A solid stroke.
    pub const fn solid(color: Rgba, width: f64) -> Self {
        Self {
            color,
            width,
            dash: Dash::Solid,
        }
    }

    /// A dashed stroke.
    pub const fn dashed(color: Rgba, width: f64) -> Self {
        Self {
            color,
            width,
            dash: Dash::Dashed,
        }
    }
}

/// Horizontal anchor of a text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// The point is the left end.
    #[default]
    Left,
    /// The point is the middle.
    Center,
    /// The point is the right end.
    Right,
}

/// Vertical anchor of a text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Baseline {
    /// The point is the top.
    Top,
    /// The point is the middle.
    #[default]
    Middle,
    /// The point is the bottom.
    Bottom,
}

/// How a text is set. Chart text is always one face with tabular digits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Color.
    pub color: Rgba,
    /// Size in pixels.
    pub size: f64,
    /// Horizontal anchor.
    pub align: Align,
    /// Vertical anchor.
    pub baseline: Baseline,
}

/// Points along the outline of a rectangle with rounded corners, clockwise from the top left,
/// for painters that draw polygons. The radius is kept within half of the shorter side.
pub fn rounded(rect: Rect, radius: f64) -> [Point; 16] {
    // Sine and cosine at 0, 30, 60 and 90 degrees: enough for corners of a few pixels
    const ARC: [(f64, f64); 4] = [(0.0, 1.0), (0.5, 0.866), (0.866, 0.5), (1.0, 0.0)];
    let r = radius.min(rect.width / 2.0).min(rect.height / 2.0).max(0.0);
    let (left, top) = (rect.x + r, rect.y + r);
    let (right, bottom) = (rect.right() - r, rect.bottom() - r);
    let mut out = [Point::new(0.0, 0.0); 16];
    for (k, &(s, c)) in ARC.iter().enumerate() {
        let (s, c) = (s * r, c * r);
        out[k] = Point::new(left - c, top - s);
        out[4 + k] = Point::new(right + s, top - c);
        out[8 + k] = Point::new(right + c, bottom + s);
        out[12 + k] = Point::new(left - s, bottom + c);
    }
    out
}

/// Where the chart draws.
pub trait Painter {
    /// Fills a rectangle.
    fn fill_rect(&mut self, rect: Rect, color: Rgba);

    /// Fills a rectangle whose top and bottom edges move between frames, covering the device
    /// rows they cut in part by the share they cover. Painters that antialias already draw
    /// `fill_rect`.
    fn fill_rect_soft(&mut self, rect: Rect, color: Rgba) {
        self.fill_rect(rect, color);
    }

    /// Fills a rectangle with rounded corners; square ones on a painter that has no others.
    fn fill_round_rect(&mut self, rect: Rect, _radius: f64, color: Rgba) {
        self.fill_rect(rect, color);
    }

    /// Fills from a polyline down (or up) to the row `floor` with a color that fades from its own
    /// opacity at the row `full` to nothing at `floor`; a flat fill at half of it on a painter
    /// without shading.
    fn fill_fade(&mut self, points: &[Point], full: f64, floor: f64, color: Rgba) {
        let _ = full;
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let mut area = Vec::with_capacity(points.len() + 2);
        area.extend_from_slice(points);
        area.push(Point::new(last.x, floor));
        area.push(Point::new(first.x, floor));
        self.fill_path(&area, color.with_alpha(f64::from(color.a) / 510.0));
    }

    /// Strokes an open polyline through the points.
    fn stroke_path(&mut self, points: &[Point], stroke: Stroke);

    /// Fills a closed polygon through the points.
    fn fill_path(&mut self, points: &[Point], color: Rgba);

    /// Fills a circle.
    fn fill_circle(&mut self, center: Point, radius: f64, color: Rgba);

    /// Writes a single line of text.
    fn text(&mut self, text: &str, at: Point, style: TextStyle);

    /// Width of a text in pixels; the default assumes typical glyphs.
    fn measure_text(&self, text: &str, size: f64) -> f64 {
        text_width(text, size)
    }

    /// Clips everything after it to a rectangle until `unclip`.
    fn clip(&mut self, rect: Rect);

    /// Ends the last `clip`.
    fn unclip(&mut self);
}

/// Advance of a typical glyph of a chart label as a share of the font size, for sizes worked out
/// before a painter measures the text.
pub const GLYPH_ADVANCE: f64 = 0.5;
/// From here on, scripts are written in full squares: Chinese, Japanese, Korean, symbols.
const FIRST_SQUARE: char = '\u{2e80}';

/// Width a text takes, for layouts made before a painter measures it: one advance per letter of
/// the chart's own face, two for a full square.
pub fn text_width(text: &str, size: f64) -> f64 {
    let glyphs = if text.is_ascii() {
        text.len()
    } else {
        text.chars()
            .map(|c| if c < FIRST_SQUARE { 1 } else { 2 })
            .sum()
    };
    glyphs as f64 * size * GLYPH_ADVANCE
}

/// One call a `Recorder` saw.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// `fill_rect`.
    Rect(Rect, Rgba),
    /// `stroke_path`.
    Stroke(Vec<Point>, Stroke),
    /// `fill_path`.
    Fill(Vec<Point>, Rgba),
    /// `fill_circle`.
    Circle(Point, f64, Rgba),
    /// `text`.
    Text(String, Point, TextStyle),
    /// `clip`.
    Clip(Rect),
    /// `unclip`.
    Unclip,
}

/// A painter that keeps every call, for tests and for replaying a frame elsewhere.
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    /// Calls in order.
    pub ops: Vec<Op>,
}

impl Recorder {
    /// Texts written, in order.
    pub fn texts(&self) -> Vec<&str> {
        self.ops
            .iter()
            .filter_map(|op| match op {
                Op::Text(t, _, _) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Rectangles filled with a color.
    pub fn rects_of(&self, color: Rgba) -> Vec<Rect> {
        self.ops
            .iter()
            .filter_map(|op| match op {
                Op::Rect(r, c) if *c == color => Some(*r),
                _ => None,
            })
            .collect()
    }
}

impl Painter for Recorder {
    fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        self.ops.push(Op::Rect(rect, color));
    }

    fn stroke_path(&mut self, points: &[Point], stroke: Stroke) {
        self.ops.push(Op::Stroke(points.to_vec(), stroke));
    }

    fn fill_path(&mut self, points: &[Point], color: Rgba) {
        self.ops.push(Op::Fill(points.to_vec(), color));
    }

    fn fill_circle(&mut self, center: Point, radius: f64, color: Rgba) {
        self.ops.push(Op::Circle(center, radius, color));
    }

    fn text(&mut self, text: &str, at: Point, style: TextStyle) {
        self.ops.push(Op::Text(text.to_owned(), at, style));
    }

    fn clip(&mut self, rect: Rect) {
        self.ops.push(Op::Clip(rect));
    }

    fn unclip(&mut self) {
        self.ops.push(Op::Unclip);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse_and_print() {
        let c = Rgba::parse("#2fbf71").unwrap();
        assert_eq!(c, Rgba::rgb(0x2f, 0xbf, 0x71));
        assert_eq!(c.to_string(), "#2fbf71");
        assert_eq!(c.with_alpha(0.5).to_string(), "#2fbf7180");
        assert_eq!(Rgba::parse("#2fbf7180").unwrap().a, 0x80);
        assert_eq!(Rgba::parse("2fbf71"), None);
        assert_eq!(Rgba::parse("#2fbf7"), None);
        assert_eq!(Rgba::parse("#zzbf71"), None);
    }

    #[test]
    fn row_colors_match_the_web_decoder() {
        assert_eq!(Rgba::from_row(f64::NAN), None);
        assert_eq!(Rgba::from_row(-1.0), None);
        assert_eq!(Rgba::from_row(255.9).unwrap().to_string(), "#0000ff");
        assert_eq!(
            Rgba::from_row(f64::from(0x0012_3456)).unwrap().to_string(),
            "#123456"
        );
        // Only the low six hex digits count, as `slice(-6)` keeps on the web
        assert_eq!(
            Rgba::from_row(f64::from(0x0ab1_2233)).unwrap().to_string(),
            "#b12233"
        );
    }

    #[test]
    fn rects_contain_their_edges() {
        let r = Rect::new(10.0, 10.0, 20.0, 5.0);
        assert!(r.contains(Point::new(10.0, 15.0)));
        assert!(r.contains(Point::new(30.0, 10.0)));
        assert!(!r.contains(Point::new(30.1, 10.0)));
        assert_eq!((r.right(), r.bottom()), (30.0, 15.0));
    }
}
