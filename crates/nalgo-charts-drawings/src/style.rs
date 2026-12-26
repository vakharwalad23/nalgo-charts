//! How one drawing looks where it differs from its tool's own look.

use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Dash, Rgba};

/// Widest line of a drawing, in pixels.
pub const MAX_LINE_WIDTH: f64 = 6.0;

// Told apart on dark and light backgrounds alike, in the order levels follow each other
const LEVELS: [Rgba; 9] = [
    Rgba::rgb(0x8b, 0x93, 0xa3),
    Rgba::rgb(0xf0, 0x5d, 0x75),
    Rgba::rgb(0xf2, 0x9d, 0x38),
    Rgba::rgb(0x3d, 0xb9, 0x79),
    Rgba::rgb(0x17, 0xad, 0xa8),
    Rgba::rgb(0x3b, 0x9e, 0xf5),
    Rgba::rgb(0x78, 0x80, 0xf8),
    Rgba::rgb(0xad, 0x74, 0xea),
    Rgba::rgb(0xe6, 0x67, 0xb0),
];

/// The color of a level by its place, going round when there are more levels than colors.
pub fn level_color(place: usize) -> Rgba {
    LEVELS
        .get(place % LEVELS.len())
        .copied()
        .unwrap_or(Rgba::rgb(0x8b, 0x93, 0xa3))
}

/// A drawing's own look; a field without a value follows its tool.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawingStyle {
    /// Line color, which tints the fill and every level as well.
    pub color: Option<Rgba>,
    /// Line width in pixels, 1 to 6.
    pub width: Option<f64>,
    /// How the lines are drawn.
    pub dash: Option<Dash>,
    /// Whether areas are filled.
    pub fill: Option<bool>,
    /// Whether the tool's own labels show.
    pub labels: Option<bool>,
}

impl DrawingStyle {
    /// A look from its stored object; `None` when a field of it does not read.
    pub fn from_json(raw: &Json) -> Option<Self> {
        let Json::Object(_) = raw else {
            return None;
        };
        let width = raw.optional("width", Json::number)?;
        if width.is_some_and(|w| !(1.0..=MAX_LINE_WIDTH).contains(&w)) {
            return None;
        }
        Some(Self {
            color: raw.optional("color", |v| Rgba::parse(v.text()?))?,
            width,
            dash: raw.optional("dash", |v| Dash::from_name(v.text()?))?,
            fill: raw.optional("fill", Json::bool)?,
            labels: raw.optional("labels", Json::bool)?,
        })
    }
}

impl From<&DrawingStyle> for Json {
    fn from(s: &DrawingStyle) -> Self {
        let color = s.color.map(|c| Self::Text(c.to_string()));
        let dash = s.dash.map(|d| Self::from(d.name()));
        let fields = [
            ("color", color),
            ("width", s.width.map(Self::Number)),
            ("dash", dash),
            ("fill", s.fill.map(Self::Bool)),
            ("labels", s.labels.map(Self::Bool)),
        ];
        let set = fields.into_iter();
        Self::Object(set.filter_map(|(k, v)| Some((k.to_owned(), v?))).collect())
    }
}
