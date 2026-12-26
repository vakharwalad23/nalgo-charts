//! The values input arrives as and the events and gestures it leads to.

use std::any::Any;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use rust_decimal::Decimal;

use super::cursor::Cursor;
use super::grab::Grab;
use crate::drawings::{DrawingPoint, Handle};
use crate::json::Json;
use crate::paint::Point;
use crate::trading::{LineButton, LineDrop, OrderType, Side};

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    /// Pressed.
    Down,
    /// Moved, pressed or not.
    Move,
    /// Released.
    Up,
    /// Taken away by the system.
    Cancel,
    /// Left the chart.
    Leave,
}

/// The device behind a pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerType {
    /// A mouse or trackpad.
    #[default]
    Mouse,
    /// A finger.
    Touch,
    /// A stylus.
    Pen,
}

/// Modifier keys held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Alt or Option.
    pub alt: bool,
    /// Control.
    pub ctrl: bool,
    /// Command or Windows.
    pub meta: bool,
    /// Shift.
    pub shift: bool,
}

/// A pointer event in chart pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    /// What happened.
    pub kind: PointerKind,
    /// Tells apart fingers of one gesture.
    pub id: i64,
    /// Device.
    pub device: PointerType,
    /// Position.
    pub at: Point,
}

/// A key press, by physical key so Option+R on a Mac reads as R.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// Physical key code, such as `KeyR` or `Escape`.
    pub code: String,
    /// Modifiers held.
    pub modifiers: Modifiers,
    /// Whether the key is repeating.
    pub repeat: bool,
}

/// Something the client acts on.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartEvent {
    /// A trade line was dropped at a new price.
    LineDropped(LineDrop),
    /// A button on a line's label was pressed.
    LineButton {
        /// Line id.
        id: String,
        /// Button.
        button: LineButton,
    },
    /// A locked line was pressed; the reason says why it cannot move.
    LineLocked {
        /// Line id.
        id: String,
        /// Why.
        reason: Option<String>,
    },
    /// A click on the price pane in click trading mode: trade at this price.
    TradeAt {
        /// Side armed.
        side: Side,
        /// Price on the tick grid.
        price: Decimal,
        /// Limit below the market for a buy, stop limit above it; the other way for a sell.
        order_type: OrderType,
    },
    /// Drawings were added, moved or removed; save `Chart::drawings`.
    DrawingsChanged,
    /// The selected drawing changed.
    DrawingSelected(Option<String>),
    /// The selected chart pattern changed, or moved to a new stage on a closed bar.
    PatternSelected(Option<super::patterns::PatternPick>),
    /// A divider drag changed pane heights; read them with `Chart::pane_share` to save them.
    PanesResized,
    /// The state of the plugin with this id changed by itself, as when a press started a replay:
    /// read it, or save it.
    Changed(&'static str),
    /// Something a plugin reports.
    Plugin(PluginEvent),
    /// The view nears the oldest bar; load older bars and `prepend` them.
    NeedHistory,
}

/// An event of a plugin: a type of its own that also reads as a name and JSON, for hosts that do
/// not know the plugin.
pub trait Event: Any + Send + Sync {
    /// The id of the plugin.
    fn plugin(&self) -> &'static str;

    /// What happened, such as `moved`.
    fn name(&self) -> &'static str;

    /// Its data, prices as strings.
    fn data(&self) -> Json;

    /// The number the C interface reports it as; the plugins of this project have their own, and
    /// 0 sends the names along with the data.
    fn code(&self) -> u32 {
        0
    }
}

/// An event some plugin raised.
#[derive(Clone)]
pub struct PluginEvent(Arc<dyn Event>);

impl PluginEvent {
    /// The event as its own type.
    pub fn of<E: Event>(&self) -> Option<&E> {
        (&*self.0 as &dyn Any).downcast_ref()
    }
}

impl Deref for PluginEvent {
    type Target = dyn Event;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl PartialEq for PluginEvent {
    fn eq(&self, other: &Self) -> bool {
        self.plugin() == other.plugin()
            && self.name() == other.name()
            && self.data() == other.data()
    }
}

impl fmt::Debug for PluginEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.plugin(), self.name(), self.data())
    }
}

impl ChartEvent {
    /// An event of a plugin.
    pub fn plugin(event: impl Event) -> Self {
        Self::Plugin(PluginEvent(Arc::new(event)))
    }

    /// The event as a plugin's own type.
    pub fn of<E: Event>(&self) -> Option<&E> {
        match self {
            Self::Plugin(event) => event.of(),
            _ => None,
        }
    }
}

/// A press a plugin holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    /// The id of the plugin.
    pub by: &'static str,
    /// The cursor meanwhile.
    pub cursor: Cursor,
    /// Whether it holds something to move or place, so a host leaves a resting finger on it
    /// instead of turning it into a crosshair.
    pub takes: bool,
}

/// A drag of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pan {
    /// The press.
    pub grab: Grab,
    /// Last position.
    pub last: Point,
    // Where the last clearly sideways stretch ended
    pub(super) turn: Point,
    /// Whether the press began on the price pane, so it can move prices.
    pub on_price: bool,
    /// Whether the press stopped a flick, so its release is no click.
    pub caught: bool,
}

impl Pan {
    pub(super) fn new(p: &Pointer, on_price: bool, caught: bool) -> Self {
        Self {
            grab: Grab::new(p),
            last: p.at,
            turn: p.at,
            on_price,
            caught,
        }
    }

    /// A pan already under way from `at`, as a press that held something else turns into one.
    pub(super) fn moving(p: &Pointer, at: Point) -> Self {
        let mut pan = Self::new(p, true, false);
        pan.grab.from = at;
        pan.grab.moved = true;
        pan.last = at;
        pan.turn = at;
        pan
    }
}

/// A press that holds a horizontal line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowGrab {
    /// The press.
    pub grab: Grab,
    /// The line's row when it was pressed.
    pub row: f64,
    /// Whether the press took the line by its label.
    pub label: bool,
}

/// Moving a drawing or one of its handles.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingGrab {
    /// Drawing id.
    pub id: String,
    /// The handle being moved, or `None` for the whole drawing.
    pub handle: Option<Handle>,
    /// The press.
    pub grab: Grab,
    /// Its points when the press began.
    pub original: Vec<DrawingPoint>,
    /// Whether this press selected it.
    pub fresh: bool,
}

/// The gesture in progress.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    /// Nothing pressed.
    Idle,
    /// Dragging the view.
    Pan(Pan),
    /// Two fingers zooming and panning.
    Pinch {
        /// Distance between them at the last move.
        distance: f64,
        /// Column midway between them at the last move.
        middle: f64,
    },
    /// Stretching the price axis.
    Axis {
        /// The press.
        grab: Grab,
        /// Last row.
        last_y: f64,
    },
    /// Dragging a trade line.
    Line(RowGrab),
    /// Whatever a plugin holds.
    Plugin(Hold),
    /// A brush stroke being drawn, in pixels.
    Brush(Vec<Point>),
    /// A divider between two panes being dragged.
    Divider(super::panes::DividerDrag),
    /// A drawing point placed by this press; a drag places the next one where it ends.
    Place(Grab),
    /// Moving a drawing or one of its handles.
    Drawing(DrawingGrab),
}

/// What an input did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    /// Whether the chart needs drawing again.
    pub redraw: bool,
    /// Events for the client, in order.
    pub events: Vec<ChartEvent>,
}

impl Response {
    /// Draws again.
    pub fn redraw() -> Self {
        Self::all(Vec::new())
    }

    /// Draws again and reports an event.
    pub fn with(event: ChartEvent) -> Self {
        Self::all(vec![event])
    }

    /// Draws again and reports these events.
    pub fn all(events: Vec<ChartEvent>) -> Self {
        Self {
            redraw: true,
            events,
        }
    }
}
