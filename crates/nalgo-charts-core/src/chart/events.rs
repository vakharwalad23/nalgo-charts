//! The values input arrives as and the events and gestures it leads to.

use rust_decimal::Decimal;

use super::grab::Grab;
use crate::drawings::{DrawingPoint, Handle};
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
    /// Replay started from a press in pick mode; read `Chart::replay` for the bars shown.
    ReplayChanged,
    /// An alert line was dragged to a new price on the tick grid; save it.
    AlertMoved {
        /// Alert id.
        id: String,
        /// New level.
        price: Decimal,
    },
    /// Alt+A asked for an alert at the crosshair's price on the tick grid.
    AlertRequested {
        /// Level.
        price: Decimal,
    },
    /// The view nears the oldest bar; load older bars and `prepend` them.
    NeedHistory,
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
    /// Dragging an alert line.
    Alert(super::alerts::AlertDrag, RowGrab),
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
    pub(crate) fn redraw() -> Self {
        Self::all(Vec::new())
    }

    pub(crate) fn with(event: ChartEvent) -> Self {
        Self::all(vec![event])
    }

    pub(crate) fn all(events: Vec<ChartEvent>) -> Self {
        Self {
            redraw: true,
            events,
        }
    }
}
