//! Drawing tools: lines, shapes, retracements, positions, notes and a brush, anchored in time and
//! price, with undo, copies and a stored form. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_core::json::Json;
//! use nalgo_charts_drawings::{DrawingTool, Drawings, DrawingsChart, drawings_json, parse_drawings};
//!
//! let mut chart = Chart::new("1m", 60_000).with(Drawings::default());
//! let saved = r#"[{"id":"a","tool":"horizontalStraightLine","points":[{"timestamp":0,"value":101}]}]"#;
//! chart.set_drawings(parse_drawings(&Json::parse(saved).unwrap()));
//! assert_eq!(chart.drawings()[0].tool, DrawingTool::HorizontalStraightLine);
//!
//! // The next presses on the chart place a line
//! chart.set_tool(Some(DrawingTool::Segment));
//! assert!(drawings_json(chart.drawings()).to_string().contains("horizontalStraightLine"));
//! ```

mod brush;
mod caption;
mod edit;
mod elliott;
mod gann;
mod geometry;
mod handles;
mod history;
mod paint;
mod placing;
mod saved;
mod shapes;
mod simplify;
mod style;
mod tool;
mod tools;
mod vwap;

use nalgo_charts_core::chart::{
    Chart, ChartEvent, Cursor, Event, Frame, Grab, Key, Pointer, Response,
};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Painter, Point};
use nalgo_charts_core::plugin::{Aim, Hooks, Place, Plugin, rank};

pub use geometry::{FIB_LEVELS, Ink, OWN_LEVEL, Prim, Sketch, hit, measure_label, pill_box, prims};
pub use handles::{Handle, handles};
pub use saved::{
    DrawingPoint, SavedDrawing, drawings_json, note_text, parse_drawing, parse_drawings,
};
pub use simplify::simplify_to;
pub use style::{DrawingStyle, MAX_LINE_WIDTH, level_color};
pub use tool::DrawingTool;
pub use tools::FIB_EXTENSION_LEVELS;

/// The name of the plugin, which `ChartEvent::Changed` carries when drawings were added, moved or
/// removed: save them.
pub const ID: &str = "drawings";
/// Longest text of a note or a label kept.
pub const MAX_NOTE_LENGTH: usize = 120;
/// Longest drawing id kept.
pub const MAX_ID_LENGTH: usize = 64;
/// Most points a stored brush path keeps.
pub const MAX_BRUSH_POINTS: usize = 512;
/// Most points a path takes.
pub const MAX_PATH_POINTS: usize = 64;

/// What the drawings report besides their changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrawingEvent {
    /// The selected drawing changed; its id, or `None` for none.
    Selected(Option<String>),
}

impl Event for DrawingEvent {
    fn plugin(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        "selected"
    }

    fn data(&self) -> Json {
        let Self::Selected(id) = self;
        Json::object([("id", id.as_deref().into())])
    }

    fn code(&self) -> u32 {
        8
    }
}

fn selected_event(id: Option<String>) -> ChartEvent {
    ChartEvent::plugin(DrawingEvent::Selected(id))
}

/// A drawing being placed point by point.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    tool: DrawingTool,
    points: Vec<DrawingPoint>,
}

// Moving a drawing or one of its handles.
#[derive(Clone, Debug, PartialEq)]
struct DrawingGrab {
    // Drawing id.
    id: String,
    // The handle being moved, or `None` for the whole drawing.
    handle: Option<Handle>,
    // The press.
    grab: Grab,
    // Its points when the press began.
    original: Vec<DrawingPoint>,
}

// The press in progress
#[derive(Clone, Debug, PartialEq)]
enum Held {
    // A brush stroke, in pixels
    Brush(Vec<Point>),
    // A point this press placed, where a drag places the next one where it ends, and the crosshair
    // from before it
    Place(Grab, Option<Point>),
    Move(DrawingGrab),
}

/// The drawings plugin.
#[derive(Clone, Debug, Default)]
pub struct Drawings {
    // From the back to the front
    list: Vec<SavedDrawing>,
    selected: Option<String>,
    hovered: Option<String>,
    hidden: bool,
    tool: Option<DrawingTool>,
    draft: Option<Draft>,
    held: Option<Held>,
    drift: Option<placing::Drift>,
    history: history::History,
    // Drawings made so far, which keeps their ids apart
    made: u64,
    // The look new drawings take
    next_style: DrawingStyle,
}

/// What a chart with drawings can do. A chart without the plugin has none and changes nothing.
pub trait DrawingsChart {
    /// Replaces the drawings, as loaded from the saved ones; there is nothing to undo after.
    fn set_drawings(&mut self, drawings: Vec<SavedDrawing>);

    /// The drawings, in the stored shape, from the back to the front.
    fn drawings(&self) -> &[SavedDrawing];

    /// The selected drawing.
    fn selected_drawing(&self) -> Option<&str>;

    /// Picks the drawing tool the next presses place, or none to stop drawing.
    fn set_tool(&mut self, tool: Option<DrawingTool>);

    /// The drawing tool in use.
    fn tool(&self) -> Option<DrawingTool>;

    /// Sets the look new drawings take.
    fn set_next_style(&mut self, style: DrawingStyle);

    /// Hides every drawing, or shows them again; hidden ones take no presses.
    fn hide_drawings(&mut self, hidden: bool);

    /// Gives a drawing another look; true when it changed.
    fn style_drawing(&mut self, id: &str, style: DrawingStyle) -> bool;

    /// Locks or frees one drawing, or every one without an id; true when one changed.
    fn lock_drawings(&mut self, id: Option<&str>, locked: bool) -> bool;

    /// Sets the text of a note or callout or the label of a line or shape, cut to the longest
    /// kept; a blank text takes a label away and leaves a note as it is. True when it changed.
    fn set_drawing_text(&mut self, id: &str, text: &str) -> bool;

    /// Adds drawings a host made over the others, leaving out one whose id is taken; true when
    /// one was added.
    fn add_drawings(&mut self, added: Vec<SavedDrawing>) -> bool;

    /// Adds a trend line for each pair of times and prices, as one step of undo; true when one
    /// was added.
    fn add_lines(&mut self, lines: &[[(i64, f64); 2]]) -> bool;

    /// Removes the drawings named in `ids` as one step of undo; locked ones stay. True when one
    /// went.
    fn remove_drawings(&mut self, ids: &[String]) -> bool;

    /// Removes one drawing, or every one without an id; locked ones stay. True when one went.
    fn delete_drawings(&mut self, id: Option<&str>) -> bool;

    /// Adds a copy of a drawing 5 bars later and selects it; true when it was added.
    fn duplicate_drawing(&mut self, id: &str) -> bool;

    /// Draws a drawing above every other one, or under them; true when the order changed.
    fn stack_drawing(&mut self, id: &str, front: bool) -> bool;

    /// Makes the change a host asks for as an object: `next` sets the look new drawings take and
    /// `hidden` hides or shows them all; `add` lists drawings in the stored shape to put on the
    /// chart and `remove` the ids of ones to take off; `id` names a drawing for its `style`,
    /// `text`, `locked` and `do` (`delete`, `duplicate`, `front`, `back`), and without an `id`
    /// `locked` and `delete` are for every one. `None`, with nothing changed, when a field does
    /// not read.
    fn edit_drawings(&mut self, ask: &Json) -> Option<Response>;

    /// Keeps a copy of the selected drawing; false when none is selected.
    fn copy_drawing(&mut self) -> bool;

    /// Adds the copied drawing again, 5 bars later, with a new id, and selects it; false when
    /// nothing was copied or its points cannot move.
    fn paste_drawing(&mut self) -> bool;
}

// Runs a change on the plugin; what a chart without it answers is the default
fn on<R: Default>(chart: &mut Chart, run: impl FnOnce(&mut Drawings, &mut Chart) -> R) -> R {
    chart.with_plugin(run).unwrap_or_default()
}

impl DrawingsChart for Chart {
    fn set_drawings(&mut self, drawings: Vec<SavedDrawing>) {
        on(self, |d, chart| d.set_drawings(chart, drawings));
    }

    fn drawings(&self) -> &[SavedDrawing] {
        self.plugin::<Drawings>().map_or(&[], |d| &d.list)
    }

    fn selected_drawing(&self) -> Option<&str> {
        self.plugin::<Drawings>()?.selected.as_deref()
    }

    fn set_tool(&mut self, tool: Option<DrawingTool>) {
        on(self, |d, chart| d.set_tool(chart, tool));
    }

    fn tool(&self) -> Option<DrawingTool> {
        self.plugin::<Drawings>()?.tool
    }

    fn set_next_style(&mut self, style: DrawingStyle) {
        on(self, |d, _| d.next_style = style);
    }

    fn hide_drawings(&mut self, hidden: bool) {
        on(self, |d, chart| d.hide_drawings(chart, hidden));
    }

    fn style_drawing(&mut self, id: &str, style: DrawingStyle) -> bool {
        on(self, |d, chart| d.style_drawing(chart, id, style))
    }

    fn lock_drawings(&mut self, id: Option<&str>, locked: bool) -> bool {
        on(self, |d, chart| d.lock_drawings(chart, id, locked))
    }

    fn set_drawing_text(&mut self, id: &str, text: &str) -> bool {
        on(self, |d, chart| d.set_drawing_text(chart, id, text))
    }

    fn add_drawings(&mut self, added: Vec<SavedDrawing>) -> bool {
        on(self, |d, chart| d.add_drawings(chart, added))
    }

    fn add_lines(&mut self, lines: &[[(i64, f64); 2]]) -> bool {
        on(self, |d, chart| d.add_lines(chart, lines))
    }

    fn remove_drawings(&mut self, ids: &[String]) -> bool {
        on(self, |d, chart| d.remove_drawings(chart, ids))
    }

    fn delete_drawings(&mut self, id: Option<&str>) -> bool {
        on(self, |d, chart| d.delete_drawings(chart, id))
    }

    fn duplicate_drawing(&mut self, id: &str) -> bool {
        on(self, |d, chart| d.duplicate_drawing(chart, id))
    }

    fn stack_drawing(&mut self, id: &str, front: bool) -> bool {
        on(self, |d, chart| d.stack_drawing(chart, id, front))
    }

    fn edit_drawings(&mut self, ask: &Json) -> Option<Response> {
        on(self, |d, chart| d.edit_drawings(chart, ask))
    }

    fn copy_drawing(&mut self) -> bool {
        on(self, |d, _| d.copy_drawing())
    }

    fn paste_drawing(&mut self) -> bool {
        on(self, Drawings::paste_drawing)
    }
}

impl Drawings {
    fn set_drawings(&mut self, chart: &mut Chart, drawings: Vec<SavedDrawing>) {
        self.history.clear();
        chart.forget_changes(ID);
        self.list = drawings;
        self.after_history(chart, true);
    }

    fn set_tool(&mut self, chart: &mut Chart, tool: Option<DrawingTool>) {
        chart.touch();
        self.tool = tool;
        self.draft = None;
    }

    // A new id for a drawing whose first point is `first`
    fn new_id(&mut self, first: Option<&DrawingPoint>) -> String {
        self.made += 1;
        let first = first.map_or(0, |p| p.timestamp.unsigned_abs());
        format!("d{first:x}{:x}", self.made)
    }
}

impl Plugin for Drawings {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        Hooks::POINTER
            | Hooks::KEYS
            | Hooks::SELECT
            | Hooks::MOTION
            | Hooks::paint(Place::Overlay)
            | Hooks::paint(Place::BelowLines)
            | Hooks::paint(Place::LowTags)
    }

    fn rank(&self) -> u8 {
        rank::DRAWINGS
    }

    fn marks(&self, _: &Chart) -> bool {
        !self.list.is_empty()
    }

    fn aim(&self) -> Aim {
        match (&self.draft, self.tool) {
            (Some(_), _) => Aim::Preview,
            (None, Some(_)) => Aim::Place,
            (None, None) => Aim::No,
        }
    }

    fn hover(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        // A tool takes every press, so nothing under it is worth pointing at
        let drawing = self.tool.is_some();
        let under = (!drawing)
            .then(|| self.drawing_at(chart, frame, p.at, p.device))
            .flatten()
            .map(|(d, _)| d.id.clone());
        let found = under.is_some();
        self.hover_drawing(chart, under);
        match (drawing, found) {
            (true, _) => Some(Cursor::Cross),
            (false, true) => Some(Cursor::Move),
            (false, false) => None,
        }
    }

    fn leave(&mut self, chart: &mut Chart) {
        self.hover_drawing(chart, None);
    }

    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        match self.tool {
            Some(DrawingTool::Brush) => {
                self.held = Some(Held::Brush(vec![p.at]));
                chart.hold(ID, Cursor::Cross, true);
                Some(Response::redraw())
            }
            Some(tool) => Some(self.place_point(chart, frame, tool, p)),
            None => self.press_drawing(chart, frame, p),
        }
    }

    fn drag(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Response {
        match &mut self.held {
            Some(Held::Brush(stroke)) => brush::extend(stroke, p.at),
            Some(Held::Place(..)) => self.move_place(chart, p),
            Some(Held::Move(_)) => self.move_drawing(chart, frame, p),
            None => Response::default(),
        }
    }

    fn release(&mut self, chart: &mut Chart, p: &Pointer, cancelled: bool) -> Response {
        match self.held.take() {
            Some(Held::Brush(stroke)) if !cancelled => self.finish_brush(chart, &stroke),
            Some(Held::Place(grab, _)) => self.end_place(chart, &grab, p, cancelled),
            Some(Held::Move(held)) => self.end_drawing(chart, held, cancelled),
            Some(Held::Brush(_)) | None => Response::redraw(),
        }
    }

    fn let_go(&mut self, chart: &mut Chart) {
        match self.held.take() {
            Some(Held::Move(held)) => {
                self.end_drawing(chart, held, true);
            }
            Some(Held::Place(..)) => self.unplace(),
            Some(Held::Brush(_)) | None => {}
        }
    }

    fn deselect(&mut self, _: &mut Chart) -> Option<ChartEvent> {
        self.selected.take().map(|_| selected_event(None))
    }

    fn busy(&self) -> bool {
        self.tool.is_some() || self.selected.is_some()
    }

    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        let m = key.modifiers;
        let plain = !m.alt && !m.ctrl && !m.meta && !m.shift;
        let command = (m.ctrl || m.meta) && !m.alt;
        let changed = match key.code.as_str() {
            "KeyC" if command && !m.shift => {
                self.copy_drawing();
                false
            }
            "KeyV" if command && !m.shift => self.paste_drawing(chart),
            "Enter" | "NumpadEnter" if plain && self.placing_path() => {
                return Some(self.finish_path(chart));
            }
            "Backspace" if plain && self.placing_path() => {
                self.unplace();
                return Some(Response::redraw());
            }
            "Delete" | "Backspace" if plain => self
                .selected
                .clone()
                .is_some_and(|id| self.delete_drawings(chart, Some(&id))),
            "Escape" => {
                self.tool = None;
                self.draft = None;
                // A drawing dragged halfway stays where the drag left it
                self.held = None;
                return None;
            }
            _ => return None,
        };
        Some(if changed {
            self.changed()
        } else {
            Response::default()
        })
    }

    fn save(&self) -> Json {
        Json::object([
            ("items", drawings_json(&self.list)),
            ("hidden", Json::Bool(self.hidden)),
            ("style", Json::from(&self.next_style)),
        ])
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        self.set_tool(chart, None);
        self.held = None;
        let items = state.get("items").map(parse_drawings);
        self.set_drawings(chart, items.unwrap_or_default());
        self.hidden = state.get("hidden").and_then(Json::bool).unwrap_or(false);
        let style = state.get("style").and_then(DrawingStyle::from_json);
        self.next_style = style.unwrap_or_default();
    }

    fn undo(&mut self, chart: &mut Chart) -> Response {
        let changed = self.history.back(&mut self.list);
        self.after_history(chart, changed)
    }

    fn redo(&mut self, chart: &mut Chart) -> Response {
        let changed = self.history.forth(&mut self.list);
        self.after_history(chart, changed)
    }

    fn step(&mut self, chart: &mut Chart, k: f64) -> (bool, bool) {
        self.step_drift(chart, k)
    }

    fn land(&mut self, _: &mut Chart) {
        self.drift = None;
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        match place {
            Place::BelowLines => self.draw_vwap_tails(chart, p, frame),
            Place::LowTags => self.draw_drawing_tags(chart, p, frame),
            _ => self.draw_drawings(chart, p, frame),
        }
    }
}

#[cfg(test)]
mod support;
#[cfg(test)]
mod tests;
