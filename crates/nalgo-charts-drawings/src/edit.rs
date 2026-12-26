//! Changes to drawings that come from controls beside the chart: look, text, lock, order, copies
//! and removal. Each one is a step of undo.

use nalgo_charts_core::chart::{Chart, Response};
use nalgo_charts_core::json::Json;

use super::{
    DrawingPoint, DrawingStyle, DrawingTool, Drawings, SavedDrawing, note_text, parse_drawing,
};

impl Drawings {
    /// Hides every drawing, or shows them again; hidden ones take no presses.
    pub(super) fn hide_drawings(&mut self, chart: &mut Chart, hidden: bool) {
        if self.hidden != hidden {
            chart.touch();
            self.hidden = hidden;
        }
    }

    // Changes one drawing, or every one without an id; whether anything changed
    fn change(
        &mut self,
        chart: &mut Chart,
        id: Option<&str>,
        edit: impl Fn(&mut SavedDrawing),
    ) -> bool {
        let before = self.list.clone();
        let picked = |d: &&mut SavedDrawing| id.is_none_or(|id| d.id == id);
        self.list.iter_mut().filter(picked).for_each(edit);
        self.settle_change(chart, before)
    }

    fn settle_change(&mut self, chart: &mut Chart, before: Vec<SavedDrawing>) -> bool {
        if before == self.list {
            return false;
        }
        chart.touch();
        self.remember(before);
        true
    }

    /// Gives a drawing another look; true when it changed.
    pub(super) fn style_drawing(
        &mut self,
        chart: &mut Chart,
        id: &str,
        style: DrawingStyle,
    ) -> bool {
        self.change(chart, Some(id), |d| d.style = style)
    }

    /// Locks or frees one drawing, or every one without an id; true when one changed.
    pub(super) fn lock_drawings(
        &mut self,
        chart: &mut Chart,
        id: Option<&str>,
        locked: bool,
    ) -> bool {
        self.change(chart, id, |d| d.locked = locked)
    }

    /// Sets the text of a note or callout or the label of a line or shape, cut to the longest
    /// kept; a blank text takes a label away and leaves a note as it is. True when it changed.
    pub(super) fn set_drawing_text(&mut self, chart: &mut Chart, id: &str, text: &str) -> bool {
        let text = note_text(text);
        self.change(chart, Some(id), |d| {
            if d.tool.takes_label() || (d.tool.has_text() && text.is_some()) {
                d.text.clone_from(&text);
            }
        })
    }

    /// Adds drawings a host made over the others, leaving out one whose id is taken; true when
    /// one was added.
    pub(super) fn add_drawings(&mut self, chart: &mut Chart, added: Vec<SavedDrawing>) -> bool {
        let before = self.list.clone();
        for d in added {
            if !self.list.iter().any(|have| have.id == d.id) {
                self.list.push(d);
            }
        }
        self.settle_change(chart, before)
    }

    /// Adds a trend line for each pair of times and prices, as one step of undo.
    pub(super) fn add_lines(&mut self, chart: &mut Chart, lines: &[[(i64, f64); 2]]) -> bool {
        let before = self.list.clone();
        for line in lines {
            let points = line.map(|(timestamp, value)| DrawingPoint { timestamp, value });
            let id = self.new_id(points.first());
            self.list.push(SavedDrawing {
                id,
                tool: DrawingTool::Segment,
                points: points.to_vec(),
                text: None,
                style: DrawingStyle::default(),
                locked: false,
            });
        }
        self.settle_change(chart, before)
    }

    /// Removes the drawings named in `ids` as one step of undo; locked ones stay. True when one
    /// went.
    pub(super) fn remove_drawings(&mut self, chart: &mut Chart, ids: &[String]) -> bool {
        self.remove_where(chart, |d| ids.contains(&d.id))
    }

    fn remove_where(&mut self, chart: &mut Chart, gone: impl Fn(&SavedDrawing) -> bool) -> bool {
        let before = self.list.clone();
        self.list.retain(|d| d.locked || !gone(d));
        let changed = self.settle_change(chart, before);
        let lost = |id: &String| !self.list.iter().any(|d| d.id == *id);
        if self.selected.as_ref().is_some_and(lost) {
            self.selected = None;
        }
        changed
    }

    /// Removes one drawing, or every one without an id; locked ones stay. True when one went.
    pub(super) fn delete_drawings(&mut self, chart: &mut Chart, id: Option<&str>) -> bool {
        self.remove_where(chart, |d| id.is_none_or(|id| d.id == id))
    }

    /// Adds a copy of a drawing 5 bars later and selects it; true when it was added.
    pub(super) fn duplicate_drawing(&mut self, chart: &mut Chart, id: &str) -> bool {
        let of = self.list.iter().find(|d| d.id == id).cloned();
        of.is_some_and(|d| self.add_copy(chart, &d).is_some())
    }

    /// Draws a drawing above every other one, or under them; true when the order changed.
    pub(super) fn stack_drawing(&mut self, chart: &mut Chart, id: &str, front: bool) -> bool {
        let before = self.list.clone();
        let Some(at) = self.list.iter().position(|d| d.id == id) else {
            return false;
        };
        let d = self.list.remove(at);
        let to = if front { self.list.len() } else { 0 };
        self.list.insert(to, d);
        self.settle_change(chart, before)
    }
}

impl Drawings {
    /// Makes the change a host asks for as an object: `next` sets the look new drawings take and
    /// `hidden` hides or shows them all; `add` lists drawings in the stored shape to put on the
    /// chart and `remove` the ids of ones to take off; `id` names a drawing for its `style`, `text`, `locked`
    /// and `do` (`delete`, `duplicate`, `front`, `back`), and without an `id` `locked` and
    /// `delete` are for every one. `None`, with nothing changed, when a field does not read.
    pub(super) fn edit_drawings(&mut self, chart: &mut Chart, ask: &Json) -> Option<Response> {
        let style = |name| ask.optional(name, DrawingStyle::from_json);
        let (next, look) = (style("next")?, style("style")?);
        let hidden = ask.optional("hidden", Json::bool)?;
        let locked = ask.optional("locked", Json::bool)?;
        let id = ask.optional("id", Json::text_owned)?;
        let text = ask.optional("text", Json::text_owned)?;
        let action = ask.optional("do", |v| {
            let known = ["delete", "duplicate", "front", "back"];
            v.text().filter(|t| known.contains(t)).map(str::to_owned)
        })?;
        // One drawing that does not read refuses them all, so a host never loses one unseen
        let add = ask.optional("add", |v| v.list()?.iter().map(parse_drawing).collect())?;
        let remove = ask.optional("remove", |v| {
            v.list()?.iter().map(Json::text_owned).collect()
        })?;
        if let Some(next) = next {
            self.next_style = next;
        }
        if let Some(hidden) = hidden {
            self.hide_drawings(chart, hidden);
        }
        let id = id.as_deref();
        let mut changed = locked.is_some_and(|on| self.lock_drawings(chart, id, on));
        changed |= remove.is_some_and(|ids: Vec<String>| self.remove_drawings(chart, &ids));
        changed |= add.is_some_and(|all: Vec<SavedDrawing>| self.add_drawings(chart, all));
        if let Some(id) = id {
            changed |= look.is_some_and(|s| self.style_drawing(chart, id, s));
            changed |= text.is_some_and(|t| self.set_drawing_text(chart, id, &t));
        }
        changed |= match (action.as_deref(), id) {
            (Some("delete"), id) => self.delete_drawings(chart, id),
            (Some("duplicate"), Some(id)) => self.duplicate_drawing(chart, id),
            (Some(side @ ("front" | "back")), Some(id)) => {
                self.stack_drawing(chart, id, side == "front")
            }
            _ => false,
        };
        Some(if changed {
            self.history_response(true)
        } else {
            Response::redraw()
        })
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
