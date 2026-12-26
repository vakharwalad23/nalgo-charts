//! The events that carry data, queued as JSON objects for the caller to read one at a time,
//! since flag bits cannot hold an id or a price.

use std::collections::VecDeque;

use nalgo_charts::chart::{ChartEvent, Response};
use nalgo_charts::json::Json;

use super::{ChartHost, Flags};

/// Most events kept for the caller; older ones are dropped past it.
pub const MAX_EVENTS: usize = 256;

/// What an event reports, numbered as the caller reads it. The plugins number their own events:
///
/// | Number | Event | Fields |
/// |---|---|---|
/// | 1 | an alert line was dragged to a new price | `id`, `price` |
/// | 2 | Alt+A asked for an alert at the crosshair | `price` |
/// | 3 | a trade crossed an alert | `id`, `price` |
/// | 4 | a trade line was dropped | `id`, `from`, `to`, `followers`, and `problem`, a `PriceProblem` code, when the price is refused |
/// | 5 | a button on a line's label was pressed | `id`, `button` |
/// | 6 | a locked line was pressed | `id`, `reason` |
/// | 7 | a click in click trading mode | `side`, `price`, `order_type` |
/// | 8 | the selected drawing changed | `id`, null for none |
/// | 9 | the selected chart pattern changed or moved to a new stage | `id` (null for none), `kind`, `label`, `scale`, `stage`, `expected`, `direction`, `quality`, `breakout`, `target`, `invalidation` |
/// | 10 | an event of any other plugin | `plugin`, `name`, `data` |
pub type EventKind = u32;

/// The number of an event whose plugin has none of its own.
pub const NAMED: EventKind = 10;

const DRAWING_SELECTED: EventKind = 8;
pub(super) const PATTERN_SELECTED: EventKind = 9;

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

fn named(plugin: &str, name: &str, data: Json) -> (EventKind, Json) {
    let fields = [
        ("plugin", plugin.into()),
        ("name", name.into()),
        ("data", data),
    ];
    (NAMED, Json::object(fields))
}

fn encode(event: &ChartEvent) -> Option<(EventKind, Json)> {
    Some(match event {
        ChartEvent::Plugin(event) => match event.code() {
            0 => named(event.plugin(), event.name(), event.data()),
            code => (code, event.data()),
        },
        ChartEvent::Changed(plugin) if *plugin != "replay" => named(plugin, "changed", Json::Null),
        ChartEvent::DrawingSelected(id) => (
            DRAWING_SELECTED,
            Json::object([("id", id.as_deref().into())]),
        ),
        ChartEvent::PatternSelected(pick) => (
            PATTERN_SELECTED,
            super::patterns::pattern_fields(pick.as_ref()),
        ),
        ChartEvent::DrawingsChanged
        | ChartEvent::PanesResized
        | ChartEvent::Changed(_)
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

    /// Flags of a response, queueing the events it carries that hold data, after those that came
    /// with no input.
    pub(super) fn respond(&mut self, response: &Response) -> Flags {
        let mut flags = Flags::of(response);
        for e in self.chart.take_events().iter().chain(&response.events) {
            if let Some((kind, fields)) = encode(e) {
                self.queue(kind, &fields);
                flags.0 |= Flags::EVENT;
            }
        }
        flags
    }
}

#[cfg(test)]
#[path = "host_events_tests.rs"]
mod tests;
