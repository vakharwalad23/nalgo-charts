//! Chart trading: exact prices from the chart, the rules an order line obeys, and the lines
//! themselves with drag, follow and buttons.

mod line;
mod lines;
mod prices;
mod rules;

pub use line::{LineButton, LineKind, LineStatus, LineTone, TradeLine};
pub(crate) use lines::to_f64;
pub use lines::{Drag, LABEL_HEIGHT, LABEL_TEXT, LineDrop, TradeLines, button_rects};
pub use prices::{InstrumentTerms, circuit_problem, from_chart, shift_price, snap_to_tick};
pub use rules::{OrderType, Side, entry_type_at};
