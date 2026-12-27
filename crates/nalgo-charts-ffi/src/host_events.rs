//! The events that carry data, queued as JSON objects for the caller to read one at a time,
//! since flag bits cannot hold an id or a price.

use std::collections::VecDeque;

use nalgo_charts_core::chart::{ChartEvent, Response};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::trading::PriceProblem;

use super::{ChartHost, Flags};

/// Most events kept for the caller; older ones are dropped past it.
pub const MAX_EVENTS: usize = 256;

/// What an event reports, numbered as the caller reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// An alert line was dragged to a new price: `id`, `price`.
    AlertMoved = 1,
    /// Alt+A asked for an alert at the crosshair: `price`.
    AlertRequested = 2,
    /// A trade crossed an alert: `id`, `price`.
    AlertFired = 3,
    /// A trade line was dropped: `id`, `from`, `to`, `followers`, and `problem`,
    /// a `PriceProblem` code, when the price is refused.
    LineDropped = 4,
    /// A button on a line's label was pressed: `id`, `button`.
    LineButton = 5,
    /// A locked line was pressed: `id`, `reason`.
    LineLocked = 6,
    /// A click in click trading mode: `side`, `price`, `order_type`.
    TradeAt = 7,
    /// The selected drawing changed: `id`, null for none.
    DrawingSelected = 8,
    /// The selected chart pattern changed or moved to a new stage: `id` (null for none), `kind`,
    /// `label`, `scale`, `stage`, `expected`, `direction`, `quality`, `breakout`, `target`,
    /// `invalidation`.
    PatternSelected = 9,
}

/// One queued event: its kind and its fields as a JSON object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedEvent {
    /// Kind.
    pub kind: EventKind,
    /// Fields, decimals as strings.
    pub text: String,
}

/// The queue and the event last taken from it.
#[derive(Clone, Debug, Default)]
pub struct Events {
    queue: VecDeque<QueuedEvent>,
    taken: Option<QueuedEvent>,
}

fn id_and_price(id: &str, price: String) -> Json {
    Json::object([("id", id.into()), ("price", price.into())])
}

fn encode(event: &ChartEvent) -> Option<(EventKind, Json)> {
    Some(match event {
        ChartEvent::AlertMoved { id, price } => {
            (EventKind::AlertMoved, id_and_price(id, price.to_string()))
        }
        ChartEvent::AlertRequested { price } => (
            EventKind::AlertRequested,
            Json::object([("price", price.to_string().into())]),
        ),
        ChartEvent::LineDropped(drop) => (
            EventKind::LineDropped,
            Json::object([
                ("id", drop.id.as_str().into()),
                ("from", drop.from.to_string().into()),
                ("to", drop.to.to_string().into()),
                (
                    "followers",
                    Json::List(
                        drop.followers
                            .iter()
                            .map(|(id, price)| id_and_price(id, price.to_string()))
                            .collect(),
                    ),
                ),
                ("problem", drop.problem.map(PriceProblem::code).into()),
            ]),
        ),
        ChartEvent::LineButton { id, button } => (
            EventKind::LineButton,
            Json::object([("id", id.as_str().into()), ("button", button.name().into())]),
        ),
        ChartEvent::LineLocked { id, reason } => (
            EventKind::LineLocked,
            Json::object([
                ("id", id.as_str().into()),
                ("reason", reason.as_deref().into()),
            ]),
        ),
        ChartEvent::TradeAt {
            side,
            price,
            order_type,
        } => (
            EventKind::TradeAt,
            Json::object([
                ("side", side.name().into()),
                ("price", price.to_string().into()),
                ("order_type", order_type.name().into()),
            ]),
        ),
        ChartEvent::DrawingSelected(id) => (
            EventKind::DrawingSelected,
            Json::object([("id", id.as_deref().into())]),
        ),
        ChartEvent::PatternSelected(pick) => (
            EventKind::PatternSelected,
            super::patterns::pattern_fields(pick.as_ref()),
        ),
        ChartEvent::DrawingsChanged
        | ChartEvent::PanesResized
        | ChartEvent::ReplayChanged
        | ChartEvent::NeedHistory => return None,
    })
}

impl ChartHost {
    /// Takes the oldest queued event so its text can be read; `None` when none is queued.
    pub fn next_event(&mut self) -> Option<EventKind> {
        self.events.taken = self.events.queue.pop_front();
        self.events.taken.as_ref().map(|e| e.kind)
    }

    /// The JSON text of the event `next_event` took, empty when none.
    pub fn event_text(&self) -> &[u8] {
        self.events
            .taken
            .as_ref()
            .map_or(&[], |e| e.text.as_bytes())
    }

    pub(super) fn queue(&mut self, kind: EventKind, fields: &Json) {
        if self.events.queue.len() >= MAX_EVENTS {
            self.events.queue.pop_front();
        }
        self.events.queue.push_back(QueuedEvent {
            kind,
            text: fields.to_string(),
        });
    }

    /// Flags of a response, queueing the events it carries that hold data.
    pub(super) fn respond(&mut self, response: &Response) -> Flags {
        let mut flags = Flags::of(response);
        for e in &response.events {
            if let Some((kind, fields)) = encode(e) {
                self.queue(kind, &fields);
                flags.0 |= Flags::EVENT;
            }
        }
        flags
    }

    /// Queues the alerts trades fired; true when any did.
    pub(super) fn queue_fired(&mut self) -> bool {
        let fired = self.chart.take_fired_alerts();
        for id in &fired {
            let price = self
                .chart
                .alerts()
                .iter()
                .find(|a| &a.id == id)
                .map(|a| a.price.to_string())
                .unwrap_or_default();
            self.queue(EventKind::AlertFired, &id_and_price(id, price));
        }
        !fired.is_empty()
    }
}

#[cfg(test)]
#[path = "host_events_tests.rs"]
mod tests;
