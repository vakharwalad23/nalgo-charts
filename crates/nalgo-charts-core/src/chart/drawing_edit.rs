//! Changes to drawings that come from controls beside the chart: look, text, lock, order, copies
//! and removal. Each one is a step of undo.

use super::Chart;
use super::events::Response;
use crate::drawings::{DrawingStyle, SavedDrawing, note_text, parse_drawing};
use crate::json::Json;

impl Chart {
    /// Sets the look new drawings take.
    pub fn set_next_style(&mut self, style: DrawingStyle) {
        self.next_style = style;
    }

    /// Hides every drawing, or shows them again; hidden ones take no presses.
    pub fn hide_drawings(&mut self, hidden: bool) {
        if self.drawings_hidden != hidden {
            self.touch();
            self.drawings_hidden = hidden;
        }
    }

    // Changes one drawing, or every one without an id; whether anything changed
    fn change(&mut self, id: Option<&str>, edit: impl Fn(&mut SavedDrawing)) -> bool {
        let before = self.drawings.clone();
        let picked = |d: &&mut SavedDrawing| id.is_none_or(|id| d.id == id);
        self.drawings.iter_mut().filter(picked).for_each(edit);
        self.settle_change(before)
    }

    fn settle_change(&mut self, before: Vec<SavedDrawing>) -> bool {
        if before == self.drawings {
            return false;
        }
        self.touch();
        self.remember(before);
        true
    }

    /// Gives a drawing another look; true when it changed.
    pub fn style_drawing(&mut self, id: &str, style: DrawingStyle) -> bool {
        self.change(Some(id), |d| d.style = style)
    }

    /// Locks or frees one drawing, or every one without an id; true when one changed.
    pub fn lock_drawings(&mut self, id: Option<&str>, locked: bool) -> bool {
        self.change(id, |d| d.locked = locked)
    }

    /// Sets the text of a note or callout or the label of a line or shape, cut to the longest
    /// kept; a blank text takes a label away and leaves a note as it is. True when it changed.
    pub fn set_drawing_text(&mut self, id: &str, text: &str) -> bool {
        let text = note_text(text);
        self.change(Some(id), |d| {
            if d.tool.takes_label() || (d.tool.has_text() && text.is_some()) {
                d.text.clone_from(&text);
            }
        })
    }

    /// Adds drawings a host made over the others, leaving out one whose id is taken; true when
    /// one was added.
    pub fn add_drawings(&mut self, added: Vec<SavedDrawing>) -> bool {
        let before = self.drawings.clone();
        for d in added {
            if !self.drawings.iter().any(|have| have.id == d.id) {
                self.drawings.push(d);
            }
        }
        self.settle_change(before)
    }

    /// Removes the drawings named in `ids` as one step of undo; locked ones stay. True when one
    /// went.
    pub fn remove_drawings(&mut self, ids: &[String]) -> bool {
        self.remove_where(|d| ids.contains(&d.id))
    }

    fn remove_where(&mut self, gone: impl Fn(&SavedDrawing) -> bool) -> bool {
        let before = self.drawings.clone();
        self.drawings.retain(|d| d.locked || !gone(d));
        let changed = self.settle_change(before);
        let lost = |id: &String| !self.drawings.iter().any(|d| d.id == *id);
        if self.selected.as_ref().is_some_and(lost) {
            self.selected = None;
        }
        changed
    }

    /// Removes one drawing, or every one without an id; locked ones stay. True when one went.
    pub fn delete_drawings(&mut self, id: Option<&str>) -> bool {
        self.remove_where(|d| id.is_none_or(|id| d.id == id))
    }

    /// Adds a copy of a drawing 5 bars later and selects it; true when it was added.
    pub fn duplicate_drawing(&mut self, id: &str) -> bool {
        let of = self.drawings.iter().find(|d| d.id == id).cloned();
        of.is_some_and(|d| self.add_copy(&d).is_some())
    }

    /// Draws a drawing above every other one, or under them; true when the order changed.
    pub fn stack_drawing(&mut self, id: &str, front: bool) -> bool {
        let before = self.drawings.clone();
        let Some(at) = self.drawings.iter().position(|d| d.id == id) else {
            return false;
        };
        let d = self.drawings.remove(at);
        let to = if front { self.drawings.len() } else { 0 };
        self.drawings.insert(to, d);
        self.settle_change(before)
    }
}

impl Chart {
    /// Makes the change a host asks for as an object: `next` sets the look new drawings take and
    /// `hidden` hides or shows them all; `add` lists drawings in the stored shape to put on the
    /// chart and `remove` the ids of ones to take off; `id` names a drawing for its `style`, `text`, `locked`
    /// and `do` (`delete`, `duplicate`, `front`, `back`), and without an `id` `locked` and
    /// `delete` are for every one. `None`, with nothing changed, when a field does not read.
    pub fn edit_drawings(&mut self, ask: &Json) -> Option<Response> {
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
            self.set_next_style(next);
        }
        if let Some(hidden) = hidden {
            self.hide_drawings(hidden);
        }
        let id = id.as_deref();
        let mut changed = locked.is_some_and(|on| self.lock_drawings(id, on));
        changed |= remove.is_some_and(|ids: Vec<String>| self.remove_drawings(&ids));
        changed |= add.is_some_and(|all: Vec<SavedDrawing>| self.add_drawings(all));
        if let Some(id) = id {
            changed |= look.is_some_and(|s| self.style_drawing(id, s));
            changed |= text.is_some_and(|t| self.set_drawing_text(id, &t));
        }
        changed |= match (action.as_deref(), id) {
            (Some("delete"), id) => self.delete_drawings(id),
            (Some("duplicate"), Some(id)) => self.duplicate_drawing(id),
            (Some(side @ ("front" | "back")), Some(id)) => self.stack_drawing(id, side == "front"),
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
#[path = "drawing_edit_tests.rs"]
mod tests;
