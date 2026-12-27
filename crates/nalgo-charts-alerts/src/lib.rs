//! Price alert lines: levels the app sets, dragged to a new price, asked for at the crosshair,
//! and fired when a trade crosses them. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_alerts::{AlertEvent, Alerts, AlertsChart};
//! use nalgo_charts_core::Chart;
//! use rust_decimal::dec;
//!
//! let mut chart = Chart::new("1m", 60_000).with(Alerts::default());
//! chart.set_alert("a", "Above 101", dec!(101), false);
//! chart.tick(0, 100.0, 1.0);
//! chart.tick(1, 102.0, 1.0);
//! let events = chart.take_events();
//! assert!(matches!(events[0].of(), Some(AlertEvent::Fired { .. })));
//! ```

use std::str::FromStr;

use nalgo_charts_core::chart::{
    Chart, ChartEvent, Cursor, Event, Follow, Frame, Key, Pointer, PointerType, Response, RowGrab,
    Taken, line_reach,
};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rect, Stroke, TextStyle};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};
use nalgo_charts_core::price::{from_chart, snap_to_tick};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

const ID: &str = "alerts";
/// Most alert lines a chart holds.
pub const MAX_ALERTS: usize = 100;
/// Longest alert id, in bytes.
const MAX_ALERT_ID: usize = 64;
/// Longest alert label, in characters.
const MAX_ALERT_LABEL: usize = 32;
/// Height of the label box at the left of a line.
const ALERT_LABEL_HEIGHT: f64 = 16.0;
/// Approximate width of one label character.
const ALERT_CHAR_PX: f64 = 6.5;

/// A price alert drawn as a line across the price pane.
#[derive(Clone, Debug, PartialEq)]
pub struct AlertLine {
    /// Stable id the client names it by.
    pub id: String,
    /// Level.
    pub price: Decimal,
    /// Shown on the line, such as `Above 24500`.
    pub label: String,
    /// Fired already; a fired alert is drawn muted and does not fire again until set again.
    pub triggered: bool,
}

// An alert held by a press: its id, where the pointer has it in price, and the press
#[derive(Clone, Debug)]
struct Drag {
    id: String,
    at: f64,
    row: RowGrab,
}

/// What the alerts report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlertEvent {
    /// An alert line was dragged to a new price on the tick grid; save it.
    Moved {
        /// Alert id.
        id: String,
        /// New level.
        price: Decimal,
    },
    /// Alt+A asked for an alert at the crosshair's price on the tick grid.
    Requested {
        /// Level.
        price: Decimal,
    },
    /// A trade crossed an alert.
    Fired {
        /// Alert id.
        id: String,
        /// Its level.
        price: Decimal,
    },
}

impl Event for AlertEvent {
    fn plugin(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Moved { .. } => "moved",
            Self::Requested { .. } => "requested",
            Self::Fired { .. } => "fired",
        }
    }

    fn data(&self) -> Json {
        match self {
            Self::Moved { id, price } | Self::Fired { id, price } => Json::object([
                ("id", id.as_str().into()),
                ("price", price.to_string().into()),
            ]),
            Self::Requested { price } => Json::object([("price", price.to_string().into())]),
        }
    }

    fn code(&self) -> u32 {
        match self {
            Self::Moved { .. } => 1,
            Self::Requested { .. } => 2,
            Self::Fired { .. } => 3,
        }
    }
}

/// The alerts plugin: up to `MAX_ALERTS` levels across the price pane.
#[derive(Clone, Debug, Default)]
pub struct Alerts {
    alerts: Vec<AlertLine>,
    drag: Option<Drag>,
}

/// What a chart with alerts can do. A chart without the plugin takes none.
pub trait AlertsChart {
    /// Adds or replaces the alert `id`; false for an empty or long id, or a chart that
    /// holds `MAX_ALERTS` already.
    fn set_alert(&mut self, id: &str, label: &str, price: Decimal, triggered: bool) -> bool;

    /// Removes the alert `id`; false when there is none.
    fn remove_alert(&mut self, id: &str) -> bool;

    /// Removes every alert.
    fn clear_alerts(&mut self);

    /// The alerts, in the order they were added.
    fn alerts(&self) -> &[AlertLine];
}

impl AlertsChart for Chart {
    fn set_alert(&mut self, id: &str, label: &str, price: Decimal, triggered: bool) -> bool {
        self.with_plugin(|held: &mut Alerts, chart| held.set(chart, id, label, price, triggered))
            .unwrap_or(false)
    }

    fn remove_alert(&mut self, id: &str) -> bool {
        self.with_plugin(|held: &mut Alerts, chart| {
            let before = held.alerts.len();
            held.alerts.retain(|a| a.id != id);
            if held.alerts.len() == before {
                return false;
            }
            if held.drag.take_if(|d| d.id == id).is_some() {
                chart.end_hold(ID);
            }
            chart.touch_top();
            true
        })
        .unwrap_or(false)
    }

    fn clear_alerts(&mut self) {
        self.with_plugin(Alerts::clear);
    }

    fn alerts(&self) -> &[AlertLine] {
        self.plugin::<Alerts>().map_or(&[], |a| &a.alerts)
    }
}

impl Alerts {
    fn set(
        &mut self,
        chart: &mut Chart,
        id: &str,
        label: &str,
        price: Decimal,
        triggered: bool,
    ) -> bool {
        if id.is_empty() || id.len() > MAX_ALERT_ID {
            return false;
        }
        let line = AlertLine {
            id: id.to_owned(),
            price,
            label: label.chars().take(MAX_ALERT_LABEL).collect(),
            triggered,
        };
        let full = self.alerts.len() >= MAX_ALERTS;
        match self.alerts.iter_mut().find(|a| a.id == id) {
            Some(alert) => *alert = line,
            None if full => return false,
            None => self.alerts.push(line),
        }
        chart.touch_top();
        true
    }

    fn clear(&mut self, chart: &mut Chart) {
        self.alerts.clear();
        self.drag = None;
        chart.end_hold(ID);
        chart.touch_top();
    }

    /// The price an alert shows at: where a drag holds it, else its level.
    fn shown(&self, alert: &AlertLine) -> f64 {
        match &self.drag {
            Some(d) if d.id == alert.id => d.at,
            _ => alert.price.to_f64().unwrap_or(f64::NAN),
        }
    }

    /// The alert line nearest `at` within `reach` pixels or holding it with its label, true with
    /// it when the label does.
    fn at(&self, frame: &Frame, at: Point, reach: f64) -> Option<(&AlertLine, bool)> {
        self.alerts
            .iter()
            .map(|a| {
                let y = frame.price.y_of(self.shown(a));
                let label = label_rect(&a.label, frame.layout.plot, y).contains(at);
                (a, label, (y - at.y).abs())
            })
            .filter(|(_, label, far)| *label || *far <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(a, label, _)| (a, label))
    }

    // A drop on the tick grid moves the alert there at once, so it does not spring back while
    // the client saves it, and re-arms it; a drop on its own level changes nothing
    fn drop(&mut self, chart: &Chart, drag: Drag) -> Response {
        let Some(to) = from_chart(drag.at).and_then(|p| snap_to_tick(p, chart.terms().tick_size))
        else {
            return Response::redraw();
        };
        let Some(alert) = self.alerts.iter_mut().find(|a| a.id == drag.id) else {
            return Response::redraw();
        };
        if to == alert.price {
            return Response::redraw();
        }
        alert.price = to;
        alert.triggered = false;
        Response::with(ChartEvent::plugin(AlertEvent::Moved {
            id: drag.id,
            price: to,
        }))
    }

    fn draw(&self, chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
        let plot = frame.layout.plot;
        for alert in &self.alerts {
            let y = frame.price.y_of(self.shown(alert));
            if y < plot.y || y > plot.bottom() {
                continue;
            }
            let color = if alert.triggered {
                chart.theme.muted
            } else {
                chart.theme.accent
            };
            p.stroke_path(
                &[Point::new(plot.x, y), Point::new(plot.right(), y)],
                Stroke::dashed(color, 1.0),
            );
            if alert.label.is_empty() {
                continue;
            }
            p.fill_rect(label_rect(&alert.label, plot, y), color);
            p.text(
                &alert.label,
                Point::new(plot.x + 9.0, y),
                TextStyle {
                    color: chart.theme.bg,
                    size: chart.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    // Alert tags step out of the last price tag and the countdown under it
    fn draw_tags(&self, chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
        if self.alerts.is_empty() {
            return;
        }
        let tall = chart.look().tag_height();
        let last_tag = chart.last_tag_span(frame);
        for a in &self.alerts {
            let v = self.shown(a);
            let mut y = frame.price.y_of(v);
            if let Some((top, bottom)) = last_tag
                && y + tall / 2.0 > top
                && y - tall / 2.0 < bottom
            {
                y = if y < (top + bottom) / 2.0 {
                    top - tall / 2.0
                } else {
                    bottom + tall / 2.0
                };
            }
            if y >= 0.0 && y <= frame.layout.plot.bottom() {
                let color = if a.triggered {
                    chart.theme.muted
                } else {
                    chart.theme.accent
                };
                chart.tag(
                    p,
                    frame,
                    y,
                    &chart.locale().numbers.text(v, chart.decimals()),
                    color,
                    chart.theme.bg,
                );
            }
        }
    }
}

/// Asks the client for an alert at the crosshair's price on the tick grid, as Alt+A does;
/// `None` when the crosshair is off the price pane.
fn requested(chart: &Chart) -> Option<Response> {
    let at = chart.crosshair()?;
    let frame = chart.frame();
    if !frame.layout.plot.contains(at) {
        return None;
    }
    let price = from_chart(frame.price.value_at(at.y))
        .and_then(|p| snap_to_tick(p, chart.terms().tick_size))?;
    Some(Response::with(ChartEvent::plugin(AlertEvent::Requested {
        price,
    })))
}

impl Plugin for Alerts {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        let paints = Hooks::paint(Place::Lines) | Hooks::paint(Place::Tags);
        paints | Hooks::TRADE | Hooks::POINTER | Hooks::KEYS | Hooks::TAGS
    }

    fn rank(&self) -> u8 {
        rank::ALERTS
    }

    // A trade fires every armed alert it reaches or passes; one that sat exactly on `before`
    // fired with the trade that reached it
    fn trade(&mut self, chart: &mut Chart, before: f64, price: f64) {
        for alert in self.alerts.iter_mut().filter(|a| !a.triggered) {
            let level = alert.price.to_f64().unwrap_or(f64::NAN);
            let up = before < level && price >= level;
            let down = before > level && price <= level;
            if up || down {
                alert.triggered = true;
                chart.touch_top();
                chart.raise(AlertEvent::Fired {
                    id: alert.id.clone(),
                    price: alert.price,
                });
            }
        }
    }

    fn marks(&self, _: &Chart) -> bool {
        !self.alerts.is_empty()
    }

    fn hover(&mut self, _: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        let reach = line_reach(PointerType::Mouse);
        self.at(frame, p.at, reach).map(|_| Cursor::Rows)
    }

    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        let (alert, label) = self.at(frame, p.at, line_reach(p.device))?;
        let at = self.shown(alert);
        self.drag = Some(Drag {
            id: alert.id.clone(),
            at,
            row: RowGrab::new(p, frame.price.y_of(at), label),
        });
        chart.hold(ID, Cursor::Rows, true);
        Some(Response::redraw())
    }

    fn drag(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Response {
        let Some(drag) = &mut self.drag else {
            return Response::default();
        };
        match drag.row.follow(p) {
            Follow::Resting => Response::default(),
            Follow::Row(y) => {
                drag.at = frame.price.value_at(y);
                Response::redraw()
            }
            Follow::Sideways(from) => {
                self.drag = None;
                chart.pan_from(p, from)
            }
        }
    }

    fn release(&mut self, chart: &mut Chart, _: &Pointer, cancelled: bool) -> Response {
        match self.drag.take() {
            Some(drag) if !cancelled && drag.row.grab.moved => self.drop(chart, drag),
            _ => Response::redraw(),
        }
    }

    fn let_go(&mut self, _: &mut Chart) {
        self.drag = None;
    }

    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        let m = key.modifiers;
        let asked = key.code == "KeyA" && m.alt && !m.ctrl && !m.meta && !m.shift && !key.repeat;
        asked.then(|| requested(chart).unwrap_or_default())
    }

    fn save(&self) -> Json {
        let alert = |a: &AlertLine| {
            Json::object([
                ("id", a.id.as_str().into()),
                ("label", a.label.as_str().into()),
                ("price", a.price.to_string().into()),
                ("triggered", Json::Bool(a.triggered)),
            ])
        };
        Json::List(self.alerts.iter().map(alert).collect())
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        self.clear(chart);
        for a in state.list().unwrap_or_default() {
            let text = |name| a.get(name).and_then(Json::text);
            let price = text("price").and_then(|p| Decimal::from_str(p).ok());
            if let (Some(id), Some(price)) = (text("id"), price) {
                let triggered = a.get("triggered").and_then(Json::bool).unwrap_or(false);
                self.set(
                    chart,
                    id,
                    text("label").unwrap_or_default(),
                    price,
                    triggered,
                );
            }
        }
    }

    fn tag_rows(&self, chart: &Chart, frame: &Frame, taken: &mut Taken) {
        for alert in &self.alerts {
            chart.take_tag_row(frame, self.shown(alert), taken);
        }
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        if place == Place::Lines {
            self.draw(chart, frame, p);
        } else {
            self.draw_tags(chart, frame, p);
        }
    }
}

// The label box at the left end of an alert line on row `y`; empty without a label
fn label_rect(label: &str, plot: Rect, y: f64) -> Rect {
    let width = match label.chars().count() {
        0 => 0.0,
        n => n as f64 * ALERT_CHAR_PX + 10.0,
    };
    Rect::new(
        plot.x + 4.0,
        y - ALERT_LABEL_HEIGHT / 2.0,
        width,
        ALERT_LABEL_HEIGHT,
    )
}

#[cfg(test)]
mod tests;
