//! The brush: one drag draws a free-hand path, simplified on release and stored by time and
//! price off the bar grid.

use super::events::{ChartEvent, Response};
use super::{Chart, Frame};
use crate::drawings::{DrawingPoint, DrawingTool, MAX_BRUSH_POINTS, SavedDrawing, simplify_to};
use crate::paint::Point;

/// Pixels the pointer travels before a stroke takes another point.
const BRUSH_STEP_PX: f64 = 3.0;
/// Most raw points one stroke collects; later moves add none.
const MAX_STROKE_POINTS: usize = 4096;
/// Pixels a simplified path may stray from the stroke.
const BRUSH_TOLERANCE_PX: f64 = 0.75;

/// Text of a new note or callout until the user writes theirs.
pub(super) const NOTE: &str = "Note";

/// Adds the pointer to a stroke once it is far enough from the last point.
pub(super) fn extend(stroke: &mut Vec<Point>, at: Point) -> Response {
    let far = stroke.last().is_none_or(|last| {
        let (dx, dy) = (at.x - last.x, at.y - last.y);
        dx * dx + dy * dy >= BRUSH_STEP_PX * BRUSH_STEP_PX
    });
    if far && stroke.len() < MAX_STROKE_POINTS {
        stroke.push(at);
        return Response::redraw();
    }
    Response::default()
}

impl Chart {
    /// Stores a finished stroke as a brush drawing; a stroke of one point stores nothing and
    /// keeps the brush picked.
    pub(super) fn finish_brush(&mut self, stroke: &[Point]) -> Response {
        let frame = self.frame();
        let kept = simplify_to(stroke, BRUSH_TOLERANCE_PX, MAX_BRUSH_POINTS);
        let points: Option<Vec<DrawingPoint>> = kept
            .iter()
            .map(|&i| self.free_point(&frame, *stroke.get(i)?))
            .collect();
        match points {
            Some(points) if points.len() >= 2 => self.add_drawing(DrawingTool::NalgoBrush, points),
            _ => Response::redraw(),
        }
    }

    // A free point follows the hand: fractional bar time and raw price, no magnet
    fn free_point(&self, frame: &Frame, at: Point) -> Option<DrawingPoint> {
        let index = self.index_at(frame, at.x);
        Some(DrawingPoint {
            timestamp: self.bars.time_at(index)?,
            value: frame.price.value_at(at.y),
        })
    }

    /// Adds a finished drawing, selects it and releases the tool.
    pub(super) fn add_drawing(&mut self, tool: DrawingTool, points: Vec<DrawingPoint>) -> Response {
        self.tool = None;
        self.remember(self.drawings.clone());
        self.drawing_seq += 1;
        let first = points.first().map_or(0, |p| p.timestamp.unsigned_abs());
        let id = format!("d{first:x}{:x}", self.drawing_seq);
        let text = tool.has_text().then(|| NOTE.to_owned());
        self.drawings.push(SavedDrawing {
            id: id.clone(),
            tool,
            points,
            text,
            style: self.next_style,
            locked: false,
        });
        self.selected = Some(id.clone());
        Response::all(vec![
            ChartEvent::DrawingsChanged,
            ChartEvent::DrawingSelected(Some(id)),
        ])
    }
}

#[cfg(test)]
#[path = "brush_tests.rs"]
mod tests;
