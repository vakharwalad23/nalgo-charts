//! Price alert lines: levels the client sets, dragged to a new price, asked for at the
//! crosshair, and fired when a trade crosses them.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

use super::events::{ChartEvent, Gesture, Pointer, Response, RowGrab};
use super::grab::{Grab, line_reach};
use super::{Chart, Frame};
use crate::paint::{Align, Baseline, Painter, Point, Rect, Stroke, TextStyle};
use crate::trading::{from_chart, snap_to_tick};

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

/// An alert dragged to a level, still to be dropped.
#[derive(Clone, Debug, PartialEq)]
pub struct AlertDrag {
    /// Alert id.
    pub id: String,
    /// Where the pointer has it, in price.
    pub at: f64,
}

impl Chart {
    /// Adds or replaces the alert `id`; false for an empty or long id, a price that is not
    /// positive, or a chart that holds `MAX_ALERTS` already.
    pub fn set_alert(&mut self, id: &str, label: &str, price: Decimal, triggered: bool) -> bool {
        if id.is_empty() || id.len() > MAX_ALERT_ID || price <= Decimal::ZERO {
            return false;
        }
        let line = AlertLine {
            id: id.to_owned(),
            price,
            label: label.chars().take(MAX_ALERT_LABEL).collect(),
            triggered,
        };
        match self.alerts.iter().position(|a| a.id == id) {
            Some(i) => self.alerts[i] = line,
            None if self.alerts.len() >= MAX_ALERTS => return false,
            None => self.alerts.push(line),
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Removes the alert `id`; false when there is none.
    pub fn remove_alert(&mut self, id: &str) -> bool {
        let before = self.alerts.len();
        self.alerts.retain(|a| a.id != id);
        if self.alerts.len() == before {
            return false;
        }
        if matches!(&self.gesture, Gesture::Alert(d, _) if d.id == id) {
            self.gesture = Gesture::Idle;
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Removes every alert.
    pub fn clear_alerts(&mut self) {
        self.alerts.clear();
        if matches!(self.gesture, Gesture::Alert(..)) {
            self.gesture = Gesture::Idle;
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// The alerts, in the order they were added.
    pub fn alerts(&self) -> &[AlertLine] {
        &self.alerts
    }

    /// Ids of alerts that trades crossed since the last call, in the order they fired.
    pub fn take_fired_alerts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.fired_alerts)
    }

    // A trade from `before` to `after` fires every armed alert it reaches or passes; one that
    // sat exactly on `before` fired with the trade that reached it
    pub(super) fn check_alerts(&mut self, before: f64, after: f64) {
        let mut fired = false;
        for alert in self.alerts.iter_mut().filter(|a| !a.triggered) {
            let level = alert.price.to_f64().unwrap_or(f64::NAN);
            let up = before < level && after >= level;
            let down = before > level && after <= level;
            if up || down {
                alert.triggered = true;
                self.fired_alerts.push(alert.id.clone());
                fired = true;
            }
        }
        if fired {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// The price an alert shows at: where a drag holds it, else its level.
    pub(super) fn alert_shown(&self, alert: &AlertLine) -> f64 {
        match &self.gesture {
            Gesture::Alert(d, _) if d.id == alert.id => d.at,
            _ => alert.price.to_f64().unwrap_or(f64::NAN),
        }
    }

    /// The alert line nearest `at` within `reach` pixels or holding it with its label, true with
    /// it when the label does.
    pub(super) fn alert_at(
        &self,
        frame: &Frame,
        at: Point,
        reach: f64,
    ) -> Option<(&AlertLine, bool)> {
        self.alerts
            .iter()
            .map(|a| {
                let y = frame.price.y_of(self.alert_shown(a));
                let label = label_rect(&a.label, frame.layout.plot, y).contains(at);
                (a, label, (y - at.y).abs())
            })
            .filter(|(_, label, far)| *label || *far <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(a, label, _)| (a, label))
    }

    pub(super) fn press_alert(&mut self, frame: &Frame, p: &Pointer) -> Option<Response> {
        let (alert, label) = self.alert_at(frame, p.at, line_reach(p.device))?;
        let at = self.alert_shown(alert);
        let id = alert.id.clone();
        self.gesture = Gesture::Alert(
            AlertDrag { id, at },
            RowGrab {
                grab: Grab::new(p),
                row: frame.price.y_of(at),
                label,
            },
        );
        Some(Response::redraw())
    }

    // A drop on the tick grid moves the alert there at once, so it does not spring back while
    // the client saves it, and re-arms it; a drop on its own level changes nothing
    pub(super) fn drop_alert(&mut self, drag: AlertDrag) -> Response {
        let Some(to) = from_chart(drag.at).and_then(|p| snap_to_tick(p, self.terms.tick_size))
        else {
            return Response::redraw();
        };
        let Some(alert) = self.alerts.iter_mut().find(|a| a.id == drag.id) else {
            return Response::redraw();
        };
        if to <= Decimal::ZERO || to == alert.price {
            return Response::redraw();
        }
        alert.price = to;
        alert.triggered = false;
        Response::with(ChartEvent::AlertMoved {
            id: drag.id,
            price: to,
        })
    }

    /// Asks the client for an alert at the crosshair's price on the tick grid, as Alt+A does;
    /// `None` when the crosshair is off the price pane.
    pub(super) fn request_alert(&self) -> Option<Response> {
        let at = self.crosshair?;
        let frame = self.frame();
        if !frame.layout.plot.contains(at) {
            return None;
        }
        let price = from_chart(frame.price.value_at(at.y))
            .and_then(|p| snap_to_tick(p, self.terms.tick_size))
            .filter(|p| *p > Decimal::ZERO)?;
        Some(Response::with(ChartEvent::AlertRequested { price }))
    }

    pub(super) fn draw_alerts(&self, p: &mut dyn Painter, frame: &Frame) {
        let plot = frame.layout.plot;
        for alert in &self.alerts {
            let y = frame.price.y_of(self.alert_shown(alert));
            if y < plot.y || y > plot.bottom() {
                continue;
            }
            let color = if alert.triggered {
                self.theme.muted
            } else {
                self.theme.accent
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
                    color: self.theme.bg,
                    size: self.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Middle,
                },
            );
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
#[path = "alerts_tests.rs"]
mod tests;
