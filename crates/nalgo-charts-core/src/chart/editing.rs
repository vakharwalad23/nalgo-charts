//! Placing and moving drawings: a press places a point, a drag places the next one where it ends,
//! and a drawing that is moved follows the pointer between bars and settles on its bars after.

use super::events::{ChartEvent, DrawingGrab, Gesture, Pointer, PointerType, Response};
use super::grab::Grab;
use super::motion::SETTLE_PX;
use super::{Chart, Draft, Frame, Magnet};
use crate::drawings::{DrawingPoint, DrawingTool, Handle, SavedDrawing, handles, hit};
use crate::paint::Point;

/// Pixels from a handle that take it, for a mouse and for a finger.
const HANDLE_REACH_PX: (f64, f64) = (8.0, 18.0);
/// Pixels from a drawing's lines that take the whole drawing, for a mouse and for a finger.
const BODY_REACH_PX: (f64, f64) = (5.0, 12.0);

/// How far, in bars, each point of a drawing shows from the bar it is stored on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drift {
    id: String,
    bars: Vec<f64>,
}

fn reach((mouse, touch): (f64, f64), device: PointerType) -> f64 {
    match device {
        PointerType::Mouse => mouse,
        PointerType::Touch | PointerType::Pen => touch,
    }
}

impl Chart {
    /// Where a drawing's points show, which a drawing being moved or settling draws between bars.
    pub(crate) fn drawing_pixels(&self, frame: &Frame, d: &SavedDrawing) -> Vec<Point> {
        if d.tool == DrawingTool::NalgoAnchoredVwap {
            return self.vwap_anchor(frame, d).into_iter().collect();
        }
        let drift = self.drift.as_ref().filter(|f| f.id == d.id);
        d.points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let off = drift.and_then(|f| f.bars.get(i)).copied().unwrap_or(0.0);
                Point::new(
                    self.x_at(frame, self.bars.index_of_time(p.timestamp) + off),
                    frame.price.y_of(p.value),
                )
            })
            .collect()
    }

    /// The topmost drawing at `at`, with the handle under it when that drawing is selected.
    pub(super) fn drawing_at(
        &self,
        frame: &Frame,
        at: Point,
        device: PointerType,
    ) -> Option<(&SavedDrawing, Option<Handle>)> {
        // A selected drawing's handles win over whatever is drawn above them
        let selected = self
            .shown_drawings()
            .iter()
            .find(|d| self.selected.as_deref() == Some(d.id.as_str()) && !d.locked);
        let near = selected.and_then(|d| {
            let grip = reach(HANDLE_REACH_PX, device);
            handles(d.tool, &self.drawing_pixels(frame, d))
                .into_iter()
                .map(|h| (h, h.at.distance(at)))
                .filter(|(_, far)| *far <= grip)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(h, _)| (d, Some(h)))
        });
        near.or_else(|| {
            let grip = reach(BODY_REACH_PX, device);
            self.shown_drawings().iter().rev().find_map(|d| {
                let pieces = self.drawing_pieces(frame, d);
                hit(&pieces, at, grip, self.text_px()).then_some((d, None))
            })
        })
    }

    pub(super) fn press_drawing(&mut self, frame: &Frame, p: &Pointer) -> Option<Response> {
        let (d, handle) = self.drawing_at(frame, p.at, p.device)?;
        let id = d.id.clone();
        let fresh = self.selected.as_deref() != Some(id.as_str());
        // A locked drawing is only selected: nothing holds it, so a drag leaves it in place
        self.gesture = if d.locked {
            Gesture::Idle
        } else {
            Gesture::Drawing(DrawingGrab {
                id: id.clone(),
                handle,
                grab: Grab::new(p),
                original: d.points.clone(),
                fresh,
            })
        };
        self.drift = None;
        if !fresh {
            return Some(Response::redraw());
        }
        self.selected = Some(id.clone());
        let mut response = Response::with(ChartEvent::DrawingSelected(Some(id)));
        response.events.extend(self.drop_pattern());
        Some(response)
    }

    pub(super) fn place_point(
        &mut self,
        frame: &Frame,
        tool: DrawingTool,
        p: &Pointer,
    ) -> Response {
        if self.ends_path(frame, p) {
            return self.finish_path();
        }
        self.gesture = Gesture::Place(Grab::new(p));
        self.put_point(frame, tool, p.at)
    }

    fn put_point(&mut self, frame: &Frame, tool: DrawingTool, at: Point) -> Response {
        let Some(point) = self.point_at(frame, at) else {
            return Response::default();
        };
        let draft = self.draft.get_or_insert_with(|| Draft {
            tool,
            points: Vec::new(),
        });
        draft.points.push(point);
        if draft.points.len() < tool.place_points() {
            return Response::redraw();
        }
        let points = tool.complete(std::mem::take(&mut draft.points));
        self.draft = None;
        self.gesture = Gesture::Idle;
        self.add_drawing(tool, points)
    }

    // A press on the last point of a path, as the second one of a double click is, ends it
    fn ends_path(&self, frame: &Frame, p: &Pointer) -> bool {
        let last = self.draft.as_ref().and_then(|d| {
            let last = d
                .points
                .last()
                .filter(|_| d.tool == DrawingTool::NalgoPath)?;
            let x = self.x_at(frame, self.bars.index_of_time(last.timestamp));
            Some(Point::new(x, frame.price.y_of(last.value)))
        });
        // A point sits on its bar's middle, up to half a bar from where it was pressed
        let grip = reach(HANDLE_REACH_PX, p.device);
        last.is_some_and(|at| {
            (at.y - p.at.y).abs() <= grip
                && (at.x - p.at.x).abs() <= grip.max(self.view.bar_space() / 2.0 + 2.0)
        })
    }

    /// Stores the path being placed; one with a single point is dropped.
    pub(super) fn finish_path(&mut self) -> Response {
        self.gesture = Gesture::Idle;
        match self.draft.take() {
            Some(d) if d.points.len() >= 2 => self.add_drawing(d.tool, d.points),
            _ => Response::redraw(),
        }
    }

    /// Whether a path is being placed.
    pub(super) fn placing_path(&self) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|d| d.tool == DrawingTool::NalgoPath)
    }

    /// Shows the draft's next point under a press that drags, on a finger as well.
    pub(super) fn move_place(&mut self, p: &Pointer) -> Response {
        let Gesture::Place(grab) = &mut self.gesture else {
            return Response::default();
        };
        if grab.travel(p.at).is_none() {
            return Response::default();
        }
        self.crosshair = Some(p.at);
        Response::redraw()
    }

    /// Places the next point where a drag ends; a plain click waits for the next press.
    pub(super) fn end_place(&mut self, grab: &Grab, p: &Pointer, cancelled: bool) -> Response {
        match self.draft.as_ref().map(|d| d.tool) {
            Some(tool) if grab.moved && !cancelled => {
                let frame = self.frame();
                self.put_point(&frame, tool, p.at)
            }
            _ => Response::redraw(),
        }
    }

    /// Takes back the point a press placed when a second finger turns it into a pinch.
    pub(super) fn unplace(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.points.pop();
            if draft.points.is_empty() {
                self.draft = None;
            }
        }
    }

    pub(super) fn move_drawing(&mut self, frame: &Frame, p: &Pointer) -> Response {
        let Gesture::Drawing(held) = &mut self.gesture else {
            return Response::default();
        };
        let Some(travel) = held.grab.travel(p.at) else {
            return Response::default();
        };
        let held = held.clone();
        let moved = match held.handle {
            Some(handle) => self.moved_handle(frame, &held.original, handle, travel, p.at),
            None => self.moved_whole(frame, &held.original, travel),
        };
        let Some((points, bars)) = moved else {
            return Response::default();
        };
        if let Some(d) = self.drawings.iter_mut().find(|d| d.id == held.id) {
            d.points = points;
        }
        // Without smoothing nothing would settle the drawing after the release
        self.drift = self.motion.on().then_some(Drift { id: held.id, bars });
        Response::redraw()
    }

    // The points with one handle moved, and how far each shows from its bar
    fn moved_handle(
        &self,
        frame: &Frame,
        original: &[DrawingPoint],
        handle: Handle,
        travel: Point,
        pointer: Point,
    ) -> Option<(Vec<DrawingPoint>, Vec<f64>)> {
        // A magnet decides where the point goes, so it reads the pointer and leaves no offset
        let free = self.settings.magnet == Magnet::Off;
        let to = if free {
            Point::new(handle.at.x + travel.x, handle.at.y + travel.y)
        } else {
            pointer
        };
        let point = self.point_at(frame, to)?;
        let mut points = original.to_vec();
        let mut bars = vec![0.0; points.len()];
        if let Some(slot) = handle.price.and_then(|i| points.get_mut(i)) {
            slot.value = point.value;
        }
        if let Some(i) = handle.time
            && let Some(slot) = points.get_mut(i)
        {
            slot.timestamp = point.timestamp;
            if free && let Some(off) = bars.get_mut(i) {
                let exact = self.index_at(frame, to.x);
                *off = exact - exact.round();
            }
        }
        Some((points, bars))
    }

    // The points all moved by the same pixels, held to whole bars
    fn moved_whole(
        &self,
        frame: &Frame,
        original: &[DrawingPoint],
        travel: Point,
    ) -> Option<(Vec<DrawingPoint>, Vec<f64>)> {
        let exact = travel.x / self.view.bar_space();
        let whole = exact.round();
        let points: Option<Vec<DrawingPoint>> = original
            .iter()
            .map(|p| {
                let index = self.bars.index_of_time(p.timestamp) + whole;
                let row = frame.price.y_of(p.value) + travel.y;
                Some(DrawingPoint {
                    timestamp: self.bars.time_at(index)?,
                    value: if travel.y == 0.0 {
                        p.value
                    } else {
                        frame.price.value_at(row)
                    },
                })
            })
            .collect();
        Some((points?, vec![exact - whole; original.len()]))
    }

    pub(super) fn end_drawing(&mut self, held: DrawingGrab, cancelled: bool) -> Response {
        let Some(d) = self.drawings.iter_mut().find(|d| d.id == held.id) else {
            return Response::redraw();
        };
        if d.points == held.original {
            return Response::redraw();
        }
        if cancelled {
            d.points = held.original;
            self.drift = None;
            return Response::redraw();
        }
        let mut before = self.drawings.clone();
        if let Some(d) = before.iter_mut().find(|d| d.id == held.id) {
            d.points = held.original;
        }
        self.remember(before);
        Response::with(ChartEvent::DrawingsChanged)
    }

    // Settles a released drawing onto its bars; whether it moved and still moves
    pub(crate) fn step_drift(&mut self, k: f64) -> (bool, bool) {
        if matches!(self.gesture, Gesture::Drawing(_)) {
            return (false, false);
        }
        let space = self.view.bar_space();
        let Some(drift) = &mut self.drift else {
            return (false, false);
        };
        let mut most = 0.0_f64;
        for off in &mut drift.bars {
            *off -= *off * k;
            most = most.max(off.abs());
        }
        let moving = most * space >= SETTLE_PX;
        if !moving {
            self.drift = None;
        }
        self.touch_view();
        (true, moving)
    }

    /// Marks the drawing under a mouse; the base layer is drawn again only when it changes.
    pub(super) fn hover_drawing(&mut self, id: Option<String>) {
        if self.hovered != id {
            self.touch_view();
            self.hovered = id;
        }
    }
}

#[cfg(test)]
#[path = "editing_tests.rs"]
mod tests;
