//! The brush: one drag draws a free-hand path, simplified on release and stored by time and
//! price off the bar grid.

use nalgo_charts_core::chart::{Chart, ChartEvent, Frame, Response};
use nalgo_charts_core::locale::words;
use nalgo_charts_core::paint::Point;

use super::{
    DrawingPoint, DrawingTool, Drawings, ID, MAX_BRUSH_POINTS, SavedDrawing, selected_event,
    simplify_to,
};

/// Pixels the pointer travels before a stroke takes another point.
const BRUSH_STEP_PX: f64 = 3.0;
/// Most raw points one stroke collects; later moves add none.
const MAX_STROKE_POINTS: usize = 4096;
/// Pixels a simplified path may stray from the stroke.
const BRUSH_TOLERANCE_PX: f64 = 0.75;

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

impl Drawings {
    /// Stores a finished stroke as a brush drawing; a stroke of one point stores nothing and
    /// keeps the brush picked.
    pub(super) fn finish_brush(&mut self, chart: &mut Chart, stroke: &[Point]) -> Response {
        let frame = chart.frame();
        let kept = simplify_to(stroke, BRUSH_TOLERANCE_PX, MAX_BRUSH_POINTS);
        let points: Option<Vec<DrawingPoint>> = kept
            .iter()
            .map(|&i| self.free_point(chart, &frame, *stroke.get(i)?))
            .collect();
        match points {
            Some(points) if points.len() >= 2 => {
                self.add_drawing(chart, DrawingTool::Brush, points)
            }
            _ => Response::redraw(),
        }
    }

    // A free point follows the hand: fractional bar time and raw price, no magnet
    fn free_point(&self, chart: &Chart, frame: &Frame, at: Point) -> Option<DrawingPoint> {
        let index = chart.index_at(frame, at.x);
        Some(DrawingPoint {
            timestamp: chart.bars().time_at(index)?,
            value: frame.price.value_at(at.y),
        })
    }

    /// Adds a finished drawing, selects it and releases the tool.
    pub(super) fn add_drawing(
        &mut self,
        chart: &mut Chart,
        tool: DrawingTool,
        points: Vec<DrawingPoint>,
    ) -> Response {
        self.tool = None;
        self.remember(chart, self.list.clone());
        let id = self.new_id(points.first());
        let text = tool
            .has_text()
            .then(|| chart.locale().words.text(words::NOTE).to_owned());
        self.list.push(SavedDrawing {
            id: id.clone(),
            tool,
            points,
            text,
            style: self.next_style,
            locked: false,
        });
        self.selected = Some(id.clone());
        Response::all(vec![ChartEvent::Changed(ID), selected_event(Some(id))])
    }
}

#[cfg(test)]
#[path = "brush_tests.rs"]
mod tests;
