//! Drawings as they are stored: reading, checking and writing them.

use super::{DrawingStyle, DrawingTool, MAX_ID_LENGTH, MAX_NOTE_LENGTH};
use nalgo_charts_core::json::Json;

/// A point of a drawing: bar open time in milliseconds and price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawingPoint {
    /// Bar open time in milliseconds.
    pub timestamp: i64,
    /// Price.
    pub value: f64,
}

/// A drawing as it is stored.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedDrawing {
    /// Unique among the instrument's drawings.
    pub id: String,
    /// Tool.
    pub tool: DrawingTool,
    /// Points by time and price.
    pub points: Vec<DrawingPoint>,
    /// The text of a note or callout, or the label of a line or shape.
    pub text: Option<String>,
    /// Its own look.
    pub style: DrawingStyle,
    /// Whether it is held in place: it neither moves nor goes with a delete.
    pub locked: bool,
}

/// A text as a drawing keeps it, cut to the longest kept; `None` for a blank one.
pub fn note_text(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.chars().take(MAX_NOTE_LENGTH).collect())
}

/// A stored drawing checked field by field; `None` when any part is unusable.
pub fn parse_drawing(raw: &Json) -> Option<SavedDrawing> {
    let id = raw.get("id")?.text()?;
    if id.is_empty() || id.len() > MAX_ID_LENGTH {
        return None;
    }
    let tool = DrawingTool::from_name(raw.get("tool")?.text()?)?;
    let points = raw
        .get("points")?
        .list()?
        .iter()
        .map(|p| {
            let timestamp = p.get("timestamp")?.number()?;
            let value = p.get("value")?.number()?;
            (timestamp.is_finite() && value.is_finite()).then_some(DrawingPoint {
                timestamp: timestamp.round() as i64,
                value,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let (fewest, most) = tool.point_range();
    if !(fewest..=most).contains(&points.len()) {
        return None;
    }
    let written = raw.get("text").and_then(Json::text).and_then(note_text);
    let text = written.filter(|_| tool.has_text() || tool.takes_label());
    if tool.has_text() && text.is_none() {
        return None;
    }
    // A look that does not read falls back to the tool's own rather than losing the drawing
    let style = raw.get("style").and_then(DrawingStyle::from_json);
    Some(SavedDrawing {
        id: id.to_owned(),
        tool,
        points,
        text,
        style: style.unwrap_or_default(),
        locked: raw.get("locked").and_then(Json::bool).unwrap_or(false),
    })
}

/// Every stored drawing that reads, in order; unreadable ones are dropped.
pub fn parse_drawings(raw: &Json) -> Vec<SavedDrawing> {
    raw.list()
        .map(|items| items.iter().filter_map(parse_drawing).collect())
        .unwrap_or_default()
}

impl From<&SavedDrawing> for Json {
    fn from(d: &SavedDrawing) -> Self {
        let points = d.points.iter().map(|p| {
            Self::object([
                ("timestamp", Self::Number(p.timestamp as f64)),
                ("value", Self::Number(p.value)),
            ])
        });
        let mut fields = vec![
            ("id".to_owned(), Self::from(d.id.as_str())),
            ("tool".to_owned(), Self::from(d.tool.name())),
            ("points".to_owned(), Self::List(points.collect())),
        ];
        if let Some(text) = &d.text {
            fields.push(("text".to_owned(), Self::from(text.as_str())));
        }
        if d.style != DrawingStyle::default() {
            fields.push(("style".to_owned(), Self::from(&d.style)));
        }
        if d.locked {
            fields.push(("locked".to_owned(), Self::Bool(true)));
        }
        Self::Object(fields)
    }
}

/// The drawings as the JSON array they are stored in.
pub fn drawings_json(drawings: &[SavedDrawing]) -> Json {
    Json::List(drawings.iter().map(Json::from).collect())
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
