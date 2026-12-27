//! What a shape is, and how it reads from the object an app writes.

use nalgo_charts_core::chart::Cursor;
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Align, Dash, Point, Rgba};

/// Longest shape id, in bytes.
const MAX_SHAPE_ID: usize = 64;
/// Longest text of a shape, in characters.
const MAX_SHAPE_TEXT: usize = 200;
/// Most points of one shape.
pub const MAX_POINTS: usize = 5_000;
/// Largest radius and text, in pixels.
const MAX_SIZE: f64 = 1_000.0;
/// Widest line, in pixels.
const MAX_WIDTH: f64 = 40.0;

/// What a shape's points make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A line through the points.
    Line,
    /// A closed area with the points around it.
    Area,
    /// A box between two corners.
    Rect,
    /// A circle of `radius` around a point.
    Circle,
    /// A text beside a point, in a box when it has a `fill` or a `color`.
    Label,
}

impl Kind {
    // Its name, and the fewest and most points it has
    const ALL: [(Self, &'static str, usize, usize); 5] = [
        (Self::Line, "line", 2, MAX_POINTS),
        (Self::Area, "area", 3, MAX_POINTS),
        (Self::Rect, "rect", 2, 2),
        (Self::Circle, "circle", 1, 1),
        (Self::Label, "label", 1, 1),
    ];
}

/// Where a point lies along the bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Across {
    /// At a time in milliseconds, which moves with the bars.
    Time(i64),
    /// At a share of the price pane's width, 0 at its left, which stays where it is.
    Share(f64),
}

/// Where a point lies up and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Up {
    /// At a price.
    Price(f64),
    /// At a share of the price pane's height, 0 at its top.
    Share(f64),
}

/// A point of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// Along the bars.
    pub x: Across,
    /// Up and down.
    pub y: Up,
    /// Pixels it stands off from there, right and down, whatever the zoom.
    pub off: (f64, f64),
}

impl Anchor {
    /// A point at a time and a price.
    pub fn at(time: i64, price: f64) -> Self {
        Self {
            x: Across::Time(time),
            y: Up::Price(price),
            off: (0.0, 0.0),
        }
    }

    fn from_json(raw: &Json) -> Option<Self> {
        let number = |name| {
            raw.get(name)
                .and_then(Json::number)
                .filter(|n| n.is_finite())
        };
        let x = match number("time") {
            Some(time) => Across::Time(time.round() as i64),
            None => Across::Share(number("x")?),
        };
        let y = match number("price") {
            Some(price) => Up::Price(price),
            None => Up::Share(number("y")?),
        };
        let off = (number("dx").unwrap_or(0.0), number("dy").unwrap_or(0.0));
        Some(Self { x, y, off })
    }
}

impl From<&Anchor> for Json {
    fn from(a: &Anchor) -> Self {
        let x = match a.x {
            Across::Time(time) => ("time", time as f64),
            Across::Share(share) => ("x", share),
        };
        let y = match a.y {
            Up::Price(price) => ("price", price),
            Up::Share(share) => ("y", share),
        };
        let all = [x, y, ("dx", a.off.0), ("dy", a.off.1)];
        let set = all
            .iter()
            .enumerate()
            .filter(|(i, (_, n))| *i < 2 || *n != 0.0);
        Self::Object(
            set.map(|(_, (name, n))| ((*name).to_owned(), Self::Number(*n)))
                .collect(),
        )
    }
}

/// Which way a reader may drag a shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drag {
    /// Not at all: a drag that starts on it pans the chart.
    #[default]
    No,
    /// Any way, by whole bars.
    Both,
    /// Along the bars only, by whole bars.
    Time,
    /// Up and down only.
    Price,
}

impl Drag {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "none" => Self::No,
            "both" => Self::Both,
            "time" => Self::Time,
            "price" => Self::Price,
            _ => return None,
        })
    }

    // The part of a drag it goes along with
    pub(crate) fn held_to(self, travel: Point) -> Point {
        let along = matches!(self, Self::Both | Self::Time);
        let up = matches!(self, Self::Both | Self::Price);
        Point::new(
            if along { travel.x } else { 0.0 },
            if up { travel.y } else { 0.0 },
        )
    }
}

fn align(name: &str) -> Option<Align> {
    Some(match name {
        "left" => Align::Left,
        "center" => Align::Center,
        "right" => Align::Right,
        _ => return None,
    })
}

/// A shape. `Shape::new` gives one that looks plain; the fields say more.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Shape {
    /// The app's name for it, unique on the chart.
    pub id: String,
    /// What its points make.
    pub kind: Kind,
    /// Its points.
    pub points: Vec<Anchor>,
    /// Line color; the theme's accent for a shape with no color at all.
    pub color: Option<Rgba>,
    /// Line width in pixels.
    pub width: f64,
    /// How the line is drawn.
    pub dash: Dash,
    /// Color inside.
    pub fill: Option<Rgba>,
    /// Radius of a circle or of a box's corners, in pixels.
    pub radius: f64,
    /// Text of a label, or in the middle of a box or circle.
    pub text: Option<String>,
    /// Text color; one that reads on the fill when it has none.
    pub text_color: Option<Rgba>,
    /// Text size in pixels; the chart's own when it has none.
    pub text_size: Option<f64>,
    /// Which end of a label its point is at.
    pub align: Align,
    /// Whether it lies under the bars instead of over them.
    pub below: bool,
    /// Which way a reader may drag it.
    pub drag: Drag,
    /// Whether a pointer finds it; one that is not found is looked through.
    pub hit: bool,
}

impl Shape {
    /// A shape in the theme's accent color.
    pub fn new(id: &str, kind: Kind, points: Vec<Anchor>) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            points,
            color: None,
            width: 1.0,
            dash: Dash::Solid,
            fill: None,
            radius: 0.0,
            text: None,
            text_color: None,
            text_size: None,
            align: Align::Left,
            below: false,
            drag: Drag::No,
            hit: true,
        }
    }

    /// A shape from an object with an `id`, a `kind` (`line`, `area`, `rect`, `circle`, `label`)
    /// and `points`, each a `time` or a share `x` with a `price` or a share `y`, and `dx` and `dy`
    /// pixels off it. The rest may be left out: `color`, `width`, `dash`, `fill`, `radius`, `text`,
    /// `text_color`, `text_size`, `align`, `below`, `drag` (`both`, `time`, `price`) and `hit`.
    /// `None` when a field does not read.
    pub fn from_json(raw: &Json) -> Option<Self> {
        let id = raw.get("id")?.text()?;
        let name = raw.get("kind")?.text()?;
        let (kind, _, fewest, most) = Kind::ALL.into_iter().find(|k| k.1 == name)?;
        let points = raw.get("points")?.list()?;
        let count = (fewest..=most).contains(&points.len());
        if id.is_empty() || id.len() > MAX_SHAPE_ID || !count {
            return None;
        }
        let points = points
            .iter()
            .map(Anchor::from_json)
            .collect::<Option<_>>()?;
        let color = |v: &Json| Rgba::parse(v.text()?);
        let size = |v: &Json| v.number().filter(|n| (0.0..=MAX_SIZE).contains(n));
        let text = |v: &Json| Some(v.text()?.chars().take(MAX_SHAPE_TEXT).collect());
        let dash = raw.optional("dash", |v| Dash::from_name(v.text()?))?;
        let drag = raw.optional("drag", |v| Drag::from_name(v.text()?))?;
        Some(Self {
            color: raw.optional("color", color)?,
            width: raw.optional("width", size)?.unwrap_or(1.0).min(MAX_WIDTH),
            dash: dash.unwrap_or(Dash::Solid),
            fill: raw.optional("fill", color)?,
            radius: raw.optional("radius", size)?.unwrap_or(0.0),
            text: raw.optional("text", text)?,
            text_color: raw.optional("text_color", color)?,
            text_size: raw.optional("text_size", size)?,
            align: raw
                .optional("align", |v| align(v.text()?))?
                .unwrap_or_default(),
            below: raw.optional("below", Json::bool)?.unwrap_or(false),
            drag: drag.unwrap_or_default(),
            hit: raw.optional("hit", Json::bool)?.unwrap_or(true),
            ..Self::new(id, kind, points)
        })
    }

    pub(crate) fn cursor(&self) -> Cursor {
        match self.drag {
            Drag::No => Cursor::Press,
            Drag::Price => Cursor::Rows,
            Drag::Both | Drag::Time => Cursor::Move,
        }
    }
}
