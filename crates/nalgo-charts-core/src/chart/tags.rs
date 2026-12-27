//! Tags on the axes: the last price with its countdown, trade lines, alerts and times.

use super::axes::LABEL_X;
use super::format::{crosshair_time, price};
use super::levels::{Taken, ink_on};
use super::{Chart, Frame};
use crate::paint::{Align, Baseline, Painter, Point, Rect, Rgba, TextStyle};
use crate::scale::{Reading, Scale};

/// Decimals of a tag on a rebased scale.
const REBASED_DECIMALS: usize = 2;
/// Corner radius of tags.
pub(crate) const TAG_RADIUS: f64 = 3.0;
/// Gap between a tag and the edges of its axis, so its rounded corners show.
const TAG_INSET: f64 = 1.0;

impl Chart {
    pub(crate) fn tag(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        y: f64,
        text: &str,
        bg: Rgba,
        fg: Rgba,
    ) {
        let axis = frame.layout.axis;
        let tall = self.look.tag_height();
        p.fill_round_rect(
            Rect::new(
                axis.x + TAG_INSET,
                y - tall / 2.0,
                axis.width - 2.0 * TAG_INSET,
                tall,
            ),
            TAG_RADIUS,
            bg,
        );
        p.text(
            text,
            Point::new(axis.x + LABEL_X, y),
            TextStyle {
                color: fg,
                size: self.text_px(),
                align: Align::Left,
                baseline: Baseline::Middle,
            },
        );
    }

    /// A time in its box on the time axis, centered on `x`.
    pub(crate) fn time_tag(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        x: f64,
        time: i64,
        bg: Rgba,
        fg: Rgba,
    ) {
        let text = crosshair_time(time, self.bars.period_ms());
        let w = p.measure_text(&text, self.text_px()) + 12.0;
        let ta = frame.layout.time_axis;
        let frame_box = Rect::new(
            x - w / 2.0,
            ta.y + TAG_INSET,
            w,
            ta.height - 2.0 * TAG_INSET,
        );
        p.fill_round_rect(frame_box, TAG_RADIUS, bg);
        p.text(
            &text,
            Point::new(x, ta.y + ta.height / 2.0),
            TextStyle {
                color: fg,
                size: self.text_px(),
                align: Align::Center,
                baseline: Baseline::Middle,
            },
        );
    }

    // Top and bottom of the last price tag and the countdown under it
    fn last_tag_span(&self, frame: &Frame) -> Option<(f64, f64)> {
        let drawn = self.drawn_last().filter(|_| self.look.labels.last_price);
        let tall = self.look.tag_height();
        drawn.map(|b| {
            let y = frame.price.y_of(b.close);
            let rows = if self.countdown_text().is_some() {
                2.0
            } else {
                1.0
            };
            (y - tall / 2.0, y - tall / 2.0 + rows * tall)
        })
    }

    /// Clears the axis labels of a scale that reach into any of the rows of `spans`.
    pub(crate) fn blank_labels(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        scale: &Scale,
        spans: &[(f64, f64)],
    ) {
        if spans.is_empty() {
            return;
        }
        let (axis, half) = (frame.layout.axis, self.text_px() / 2.0);
        for t in scale.ticks().0 {
            let at = scale.y_of(t);
            if spans
                .iter()
                .any(|&(top, bottom)| at + half > top && at - half < bottom)
            {
                let row = Rect::new(
                    axis.x + 1.0,
                    at - half - 1.0,
                    axis.width - 2.0,
                    2.0 * half + 2.0,
                );
                p.fill_rect(row, self.theme.bg);
            }
        }
    }

    pub(crate) fn draw_axis_tags(&self, p: &mut dyn Painter, frame: &Frame) {
        self.draw_drawing_tags(p, frame);
        let tall = self.look.tag_height();
        let last_tag = self.last_tag_span(frame);
        let mut taken = Taken::default();
        if let Some((top, bottom)) = last_tag {
            taken.add(top, bottom);
        }
        let orders = self.lines.lines().iter().map(|l| self.lines.shown_price(l));
        let alerts = self.alerts().iter().map(|a| self.alert_shown(a));
        for y in orders.chain(alerts).map(|v| frame.price.y_of(v)) {
            taken.add(y - tall / 2.0, y + tall / 2.0);
        }
        // Labels a tag would half cover go first, since they sit in the cached base layer while
        // the tags move with every tick
        if let Some(span) = last_tag {
            self.blank_labels(p, frame, &frame.price, &[span]);
        }
        self.draw_level_tags(p, frame, &mut taken);
        if let (Some(last), Some(drawn), Some(_)) = (self.bars.last(), self.drawn_last(), last_tag)
        {
            let color = if drawn.close >= drawn.open {
                self.theme.up
            } else {
                self.theme.down
            };
            // The tag sits where the gliding bar is drawn and reads the real last price
            let y = frame.price.y_of(drawn.close);
            let text = self.price_text(&frame.price, last.close, self.tag_decimals(&frame.price));
            self.tag(p, frame, y, &text, color, ink_on(color));
            if let Some(left) = self.countdown_text() {
                self.tag(p, frame, y + tall, &left, color, ink_on(color));
            }
        }
        for l in self.lines.lines() {
            let v = self.lines.shown_price(l);
            let y = frame.price.y_of(v);
            if y >= 0.0 && y <= frame.layout.plot.bottom() {
                self.tag(
                    p,
                    frame,
                    y,
                    &price(v, self.decimals()),
                    self.tone(l.tone),
                    self.theme.bg,
                );
            }
        }
        // Alert tags step out of the last price tag and the countdown under it
        for a in self.alerts() {
            let v = self.alert_shown(a);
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
                    self.theme.muted
                } else {
                    self.theme.accent
                };
                self.tag(
                    p,
                    frame,
                    y,
                    &price(v, self.decimals()),
                    color,
                    self.theme.bg,
                );
            }
        }
    }

    // Price tags keep the instrument's decimals or their unit's; rebased ones show two
    pub(crate) fn tag_decimals(&self, scale: &Scale) -> usize {
        match (scale.reads.kind, &self.look.unit) {
            (Reading::Percent | Reading::Index, _) => REBASED_DECIMALS,
            (Reading::Unit, Some(unit)) => unit.decimals(self.decimals()),
            (Reading::Plain | Reading::Unit, _) => self.decimals(),
        }
    }
}
