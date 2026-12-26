//! Pointer input: presses, drags, hovers and pinches in, events for the client out. Mouse and
//! touch share one path; two touches pinch to zoom.

use super::cursor::Cursor;
use super::events::{ChartEvent, Gesture, Pan, Pointer, PointerKind, PointerType, Response};
use super::grab::Grab;
use super::{Chart, Frame};
use crate::drawings::DrawingTool;
use crate::paint::Point;
use crate::trading::{entry_type_at, from_chart, snap_to_tick};

impl Chart {
    /// Handles a pointer event of a host that has no event times: `pointer_at` without a time.
    pub fn pointer(&mut self, p: Pointer) -> Response {
        self.pointer_at(p, f64::NAN)
    }

    /// Handles a pointer event at `time_ms`, a monotonic clock in milliseconds. The times give a
    /// flick its speed and tell a double click; without them (not finite) there is neither.
    pub fn pointer_at(&mut self, p: Pointer, time_ms: f64) -> Response {
        self.clock = time_ms;
        self.coarse = p.device != PointerType::Mouse;
        // A hover with no gesture and no drawing being placed moves only the crosshair, which
        // the frame overlay draws; a draft previews its next point at the crosshair in the body
        let hover = matches!(p.kind, PointerKind::Move | PointerKind::Leave)
            && matches!(self.gesture, Gesture::Idle)
            && self.draft.is_none();
        if !hover {
            self.touch_view();
        }
        let response = match p.kind {
            PointerKind::Down => self.down(p),
            PointerKind::Move => self.moved(p),
            PointerKind::Up => {
                let response = self.up(p, false);
                // The mouse is still over the chart, on whatever the release left under it
                if p.device == PointerType::Mouse && matches!(self.gesture, Gesture::Idle) {
                    self.hover(p);
                }
                response
            }
            PointerKind::Cancel => self.up(p, true),
            PointerKind::Leave => {
                self.crosshair = None;
                self.cursor = Cursor::Cross;
                self.hover_drawing(None);
                self.leave_plugins();
                Response::redraw()
            }
        };
        if let Some(cursor) = self.held_cursor() {
            self.cursor = cursor;
        }
        response
    }

    fn down(&mut self, p: Pointer) -> Response {
        // A press on a chart still running from a flick only stops it
        let caught = self.flow.flicking();
        self.stop_flow();
        self.track.clear();
        self.track.push(self.clock, p.at.x);
        self.pointers.retain(|(id, _)| *id != p.id);
        self.pointers.push((p.id, p.at));
        if let [(_, a), (_, b)] = self.pointers.as_slice() {
            let (distance, middle) = (a.distance(*b), (a.x + b.x) / 2.0);
            self.drop_gesture();
            self.gesture = Gesture::Pinch { distance, middle };
            return Response::redraw();
        }
        // A press whose end never came
        if matches!(self.gesture, Gesture::Plugin(_)) {
            self.drop_gesture();
        }
        let frame = self.frame();
        let plot = frame.layout.plot;
        if p.device != PointerType::Mouse {
            self.crosshair = None;
        }
        let on_price = plot.contains(p.at);
        if caught {
            self.gesture = Gesture::Pan(Pan::new(&p, on_price, true));
            return Response::default();
        }
        if let Some(r) = self.press_divider(&frame.layout, &p) {
            return r;
        }
        if self
            .auto_button(&frame.layout)
            .is_some_and(|r| r.contains(p.at))
        {
            self.fit_price();
            return Response::redraw();
        }
        if frame.layout.axis.contains(p.at) && p.at.y <= plot.bottom() {
            self.gesture = Gesture::Axis {
                grab: Grab::new(&p),
                last_y: p.at.y,
            };
            return Response::redraw();
        }
        if on_price && let Some(r) = self.press_price(&frame, &p) {
            return r;
        }
        self.gesture = Gesture::Pan(Pan::new(&p, on_price, false));
        Response::default()
    }

    // What a press on the price pane takes before it pans
    fn press_price(&mut self, frame: &Frame, p: &Pointer) -> Option<Response> {
        if let Some(r) = self.press_line(frame, p) {
            return Some(r);
        }
        if let Some(r) = self.press_plugins(frame, p) {
            return Some(r);
        }
        if self.replay_pick {
            return Some(self.pick_replay(frame, p.at));
        }
        if self.tool == Some(DrawingTool::Brush) {
            self.gesture = Gesture::Brush(vec![p.at]);
            return Some(Response::redraw());
        }
        if let Some(tool) = self.tool {
            return Some(self.place_point(frame, tool, p));
        }
        self.press_drawing(frame, p)
    }

    // Ends what the first finger held when a second one lands, leaving nothing half moved
    fn drop_gesture(&mut self) {
        self.lines.cancel();
        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Drawing(held) => {
                self.end_drawing(held, true);
            }
            Gesture::Divider(drag) => {
                self.end_divider(drag, true);
            }
            Gesture::Place(_) => self.unplace(),
            Gesture::Plugin(held) => {
                self.tell_holder(held.by, &mut |plugin, chart| {
                    plugin.let_go(chart);
                    Response::default()
                });
            }
            Gesture::Idle
            | Gesture::Pan(_)
            | Gesture::Pinch { .. }
            | Gesture::Axis { .. }
            | Gesture::Line(_)
            | Gesture::Brush(_) => {}
        }
    }

    fn moved(&mut self, p: Pointer) -> Response {
        if let Some(slot) = self.pointers.iter_mut().find(|(id, _)| *id == p.id) {
            slot.1 = p.at;
        }
        if p.device == PointerType::Mouse
            && matches!(
                self.gesture,
                Gesture::Pan(_)
                    | Gesture::Line(_)
                    | Gesture::Plugin(_)
                    | Gesture::Drawing(_)
                    | Gesture::Brush(_)
            )
        {
            self.crosshair = self.inside(p.at).then_some(p.at);
        }
        match &mut self.gesture {
            Gesture::Idle => self.hover(p),
            Gesture::Pinch { .. } => self.move_pinch(),
            Gesture::Pan(_) => self.move_pan(&p),
            Gesture::Axis { .. } => self.move_axis(p.at),
            Gesture::Divider(_) => self.move_divider(p.at),
            Gesture::Brush(stroke) => super::brush::extend(stroke, p.at),
            Gesture::Place(_) => self.move_place(&p),
            Gesture::Line(_) => self.move_line(&self.frame(), &p),
            Gesture::Plugin(held) => {
                let (by, frame) = (held.by, self.frame());
                self.tell_holder(by, &mut |plugin, chart| plugin.drag(chart, &frame, &p))
            }
            Gesture::Drawing(_) => self.move_drawing(&self.frame(), &p),
        }
    }

    fn inside(&self, at: Point) -> bool {
        let layout = self.layout();
        layout.plot.contains(at) || layout.panes.iter().any(|(_, r)| r.contains(at))
    }

    fn hover(&mut self, p: Pointer) -> Response {
        let mouse = p.device == PointerType::Mouse;
        self.crosshair = (self.inside(p.at) && (mouse || self.tool.is_some())).then_some(p.at);
        if !mouse {
            return Response::redraw();
        }
        let layout = self.layout();
        if self.divider_at(&layout, p.at, p.device).is_some() {
            self.cursor = Cursor::Rows;
            self.hover_drawing(None);
            self.leave_plugins();
            return Response::redraw();
        }
        // Fitting the scales reads every visible row, which only something to hover is worth
        let marks = self.manual.is_some()
            || !(self.lines.lines().is_empty()
                && self.drawings.is_empty()
                && self.patterns.is_empty()
                && !self.plugins_have_marks());
        if !marks {
            let on_axis = layout.axis.contains(p.at) && p.at.y <= layout.plot.bottom();
            self.cursor = if on_axis { Cursor::Rows } else { Cursor::Cross };
            return Response::redraw();
        }
        let frame = self.frame();
        let mut cursor = self.cursor_at(&frame, p.at);
        let mut free = cursor == Cursor::Cross && layout.plot.contains(p.at);
        let over = free.then(|| self.hover_plugins(&frame, &p));
        match over {
            Some(Some(taken)) => (cursor, free) = (taken, false),
            Some(None) => {}
            None => self.leave_plugins(),
        }
        free &= self.tool.is_none() && !self.replay_pick;
        let under = free
            .then(|| self.drawing_at(&frame, p.at, p.device))
            .flatten()
            .map(|(d, _)| d.id.clone());
        if under.is_some() {
            cursor = Cursor::Move;
        } else if free && self.pattern_at(&frame, p.at).is_some() {
            cursor = Cursor::Press;
        }
        self.cursor = cursor;
        self.hover_drawing(under);
        Response::redraw()
    }

    fn move_pinch(&mut self) -> Response {
        let Gesture::Pinch {
            distance: before,
            middle,
        } = &mut self.gesture
        else {
            return Response::default();
        };
        let [(_, a), (_, b)] = self.pointers.as_slice() else {
            return Response::default();
        };
        let (now, mid) = (a.distance(*b), (a.x + b.x) / 2.0);
        let (ratio, dx) = (now / *before, mid - *middle);
        (*before, *middle) = (now, mid);
        // Both fingers moving the same way pan while they zoom, so the bars stay under them
        let panned = self.pan_now(dx);
        if ratio.is_finite() && ratio > 0.0 {
            let zoomed = self.zoom_by(ratio.ln(), mid, false);
            return if panned.events.is_empty() {
                zoomed
            } else {
                panned
            };
        }
        panned
    }

    fn up(&mut self, p: Pointer, cancelled: bool) -> Response {
        self.pointers.retain(|(id, _)| *id != p.id);
        let gesture = std::mem::replace(&mut self.gesture, Gesture::Idle);
        if p.device != PointerType::Mouse {
            self.crosshair = None;
        }
        match gesture {
            Gesture::Line(row) if cancelled || !row.grab.moved => {
                self.lines.cancel();
                Response::redraw()
            }
            Gesture::Line(_) => match self.lines.drop_line(&self.terms) {
                Some(drop) => Response::with(ChartEvent::LineDropped(drop)),
                None => Response::redraw(),
            },
            Gesture::Plugin(held) => self.tell_holder(held.by, &mut |plugin, chart| {
                plugin.release(chart, &p, cancelled)
            }),
            Gesture::Brush(_) if cancelled => Response::redraw(),
            Gesture::Brush(stroke) => self.finish_brush(&stroke),
            Gesture::Drawing(held) => self.end_drawing(held, cancelled),
            Gesture::Divider(drag) => self.end_divider(drag, cancelled),
            Gesture::Place(grab) => self.end_place(&grab, &p, cancelled),
            Gesture::Axis { grab, .. } if !grab.moved && !cancelled => self.click_axis(),
            Gesture::Pan(pan) if !pan.grab.moved && !cancelled && !pan.caught => self.click(p.at),
            Gesture::Pan(pan) => {
                if !cancelled {
                    self.end_pan(&pan, &p);
                }
                Response::redraw()
            }
            Gesture::Pinch { .. } => {
                // The finger still down carries on as a pan from where it is
                if let [(id, at)] = *self.pointers.as_slice() {
                    let left = Pointer { id, at, ..p };
                    self.gesture = Gesture::Pan(Pan::moving(&left, at));
                    self.track.clear();
                }
                Response::redraw()
            }
            Gesture::Idle | Gesture::Axis { .. } => Response::redraw(),
        }
    }

    fn click(&mut self, at: Point) -> Response {
        let frame = self.frame();
        if let Some(r) = self.click_pattern(&frame, at) {
            return r;
        }
        if let Some(side) = self.settings.click_trade
            && frame.layout.plot.contains(at)
        {
            let price = from_chart(frame.price.value_at(at.y))
                .and_then(|v| snap_to_tick(v, self.terms.tick_size));
            if let Some(price) = price {
                let order_type = entry_type_at(side, price, self.ltp());
                return Response::with(ChartEvent::TradeAt {
                    side,
                    price,
                    order_type,
                });
            }
        }
        self.drop_selection()
    }

    // Lets go of the selected drawing and pattern
    pub(super) fn drop_selection(&mut self) -> Response {
        let mut events = Vec::new();
        if self.selected.take().is_some() {
            events.push(ChartEvent::DrawingSelected(None));
        }
        events.extend(self.drop_pattern());
        Response {
            redraw: !events.is_empty(),
            events,
        }
    }
}
