//! Pointer, wheel and pinch input with the time of each event, and the cursor it asks for.

use nalgo_charts_core::chart::{Cursor, Pointer, PointerKind, PointerType};
use nalgo_charts_core::paint::Point;

use super::{ChartHost, Flags};

/// A point and the time of an event there, in milliseconds of any monotonic clock; a time that
/// is not finite counts as none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Column.
    pub x: f64,
    /// Row.
    pub y: f64,
    /// Event time.
    pub at_ms: f64,
}

impl Spot {
    /// A point of a host that has no event times.
    pub fn untimed(x: f64, y: f64) -> Self {
        let at_ms = f64::NAN;
        Self { x, y, at_ms }
    }

    fn point(self) -> Point {
        Point::new(self.x, self.y)
    }
}

impl ChartHost {
    /// A pointer event; `kind` 0 down, 1 move, 2 up, 3 cancel, 4 leave and `device` 0 mouse,
    /// 1 touch, 2 pen.
    pub fn pointer(&mut self, kind: u32, id: i32, device: u32, spot: Spot) -> Flags {
        let kind = match kind {
            0 => PointerKind::Down,
            1 => PointerKind::Move,
            2 => PointerKind::Up,
            3 => PointerKind::Cancel,
            _ => PointerKind::Leave,
        };
        let device = match device {
            1 => PointerType::Touch,
            2 => PointerType::Pen,
            _ => PointerType::Mouse,
        };
        let pointer = Pointer {
            kind,
            id: i64::from(id),
            device,
            at: spot.point(),
        };
        let response = self.chart.pointer_at(pointer, spot.at_ms);
        self.respond(&response)
    }

    /// A wheel or trackpad scroll at a point.
    pub fn wheel(&mut self, dx: f64, dy: f64, spot: Spot) -> Flags {
        let response = self.chart.wheel_at(dx, dy, spot.point(), spot.at_ms);
        self.respond(&response)
    }

    /// A trackpad pinch that scales by `factor` about a point.
    pub fn pinch(&mut self, factor: f64, x: f64, y: f64) -> Flags {
        let response = self.chart.pinch(factor, Point::new(x, y));
        self.respond(&response)
    }

    /// The cursor for where the mouse is: 0 crosshair, 1 rows, 2 move, 3 grabbing, 4 press.
    pub fn cursor(&self) -> u32 {
        match self.chart.cursor() {
            Cursor::Cross => 0,
            Cursor::Rows => 1,
            Cursor::Move => 2,
            Cursor::Grabbing => 3,
            Cursor::Press => 4,
        }
    }

    /// Whether the press in progress holds something to move or place.
    pub fn holding(&self) -> bool {
        self.chart.holding()
    }
}
