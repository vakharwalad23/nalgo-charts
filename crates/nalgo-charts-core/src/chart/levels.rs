//! Prices marked across the pane and on the axis: the best bid and ask, the previous close,
//! the highest and lowest price on screen and the last values of what plugins draw, with the tags kept
//! clear of each other.

use super::tags::TAG_RADIUS;
use super::{Chart, Frame};
use crate::paint::{Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle};
use crate::scale::Scale;

/// Length of the line from a high or low marker to its price, and the radius of its dot.
const LEADER_PX: f64 = 18.0;
const DOT_PX: f64 = 2.0;
/// Gap between a marker's line and its text, and between a tag and the name beside it.
const GAP_PX: f64 = 4.0;
/// Room on either side of the name beside a tag.
const NAME_PAD_PX: f64 = 5.0;
/// Opacity of the bid, ask and previous close lines.
const LINE_ALPHA: f64 = 0.7;

/// Prices the host knows beside the bars; `None` hides what shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quote {
    /// Best bid.
    pub bid: Option<f64>,
    /// Best ask.
    pub ask: Option<f64>,
    /// The previous session's close.
    pub previous_close: Option<f64>,
}

/// A value of a plugin to show as a tag on the axis, moved clear of the ones there.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueTag<'a> {
    /// Where it belongs.
    pub y: f64,
    /// The value as text.
    pub text: String,
    /// A name to show beside it in the pane.
    pub name: Option<&'a str>,
    /// Its background.
    pub color: Rgba,
}

/// Rows already taken on the axis, top and bottom each.
#[derive(Debug, Default)]
pub struct Taken(Vec<(f64, f64)>);

impl Taken {
    /// Takes the rows from `top` to `bottom`.
    pub fn add(&mut self, top: f64, bottom: f64) {
        self.0.push((top, bottom));
    }

    fn free(&self, y: f64, half: f64) -> bool {
        !self
            .0
            .iter()
            .any(|(top, bottom)| y + half > *top && y - half < *bottom)
    }

    // The free row nearest `y` for a tag `half` tall either way, between `lo` and `hi`; `y`
    // itself when nothing is free
    fn place(&mut self, y: f64, half: f64, (lo, hi): (f64, f64)) -> f64 {
        let at = if self.free(y, half) {
            y
        } else {
            self.0
                .iter()
                .flat_map(|(top, bottom)| [top - half, bottom + half])
                .filter(|c| *c >= lo && *c <= hi && self.free(*c, half))
                .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
                .unwrap_or(y)
        };
        self.add(at - half, at + half);
        at
    }
}

/// Black or white, whichever reads better on `back`.
pub fn ink_on(back: Rgba) -> Rgba {
    // Perceived brightness; the exact luminance needs a power per channel for the same answer
    let light = 0.299 * f64::from(back.r) + 0.587 * f64::from(back.g) + 0.114 * f64::from(back.b);
    if light > 140.0 {
        Rgba::rgb(0x0b, 0x0d, 0x10)
    } else {
        Rgba::rgb(0xff, 0xff, 0xff)
    }
}

/// A placed tag at the axis.
struct LevelTag<'a> {
    y: f64,
    text: String,
    name: Option<&'a str>,
    back: Rgba,
}

impl Chart {
    /// Sets the best bid, the best ask and the previous close; a price that is not finite counts
    /// as none. False when nothing changed.
    pub fn set_quote(&mut self, quote: Quote) -> bool {
        let usable = |p: Option<f64>| p.filter(|v| v.is_finite());
        let quote = Quote {
            bid: usable(quote.bid),
            ask: usable(quote.ask),
            previous_close: usable(quote.previous_close),
        };
        let changed = quote != self.quote;
        if changed {
            self.quote = quote;
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    // Price, color, whether it has a line and whether it has a tag
    fn quote_levels(&self) -> [(Option<f64>, Rgba, bool, bool); 3] {
        let (q, l) = (&self.quote, &self.look.labels);
        [
            (
                q.previous_close,
                self.theme.muted,
                l.previous_close,
                l.previous_close,
            ),
            (q.bid, self.theme.up, l.bid_ask_lines, l.bid_ask),
            (q.ask, self.theme.down, l.bid_ask_lines, l.bid_ask),
        ]
    }

    pub(crate) fn draw_level_lines(&self, p: &mut dyn Painter, frame: &Frame) {
        let plot = frame.layout.plot;
        for (level, color, line, _) in self.quote_levels() {
            let Some(y) = level.filter(|_| line).map(|v| frame.price.y_of(v)) else {
                continue;
            };
            let stroke = Stroke {
                color: color.with_alpha(LINE_ALPHA),
                width: 1.0,
                dash: crate::paint::Dash::Dotted,
            };
            p.stroke_path(
                &[Point::new(plot.x, y), Point::new(plot.right(), y)],
                stroke,
            );
        }
    }

    /// Marks the highest and lowest price on screen with a dot, a line and the price.
    pub(crate) fn draw_high_low(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some((from, to)) = frame.visible.filter(|_| self.look.labels.high_low) else {
            return;
        };
        let line = self.settings.chart_type.is_line();
        let mut high: Option<(usize, f64)> = None;
        let mut low: Option<(usize, f64)> = None;
        for i in from..=to {
            let Some(b) = self.drawn_series_bar(i) else {
                break;
            };
            let (h, l) = if line {
                (b.close, b.close)
            } else {
                (b.high, b.low)
            };
            if high.is_none_or(|(_, v)| h > v) {
                high = Some((i, h));
            }
            if low.is_none_or(|(_, v)| l < v) {
                low = Some((i, l));
            }
        }
        let plot = frame.layout.plot;
        let color = self.theme.text;
        for (i, value) in [high, low].into_iter().flatten() {
            let (x, y) = (self.x_at(frame, i as f64), frame.price.y_of(value));
            if x < plot.x || x > plot.right() {
                continue;
            }
            // Towards the side with more room
            let (way, align) = if x > plot.x + plot.width / 2.0 {
                (-1.0, Align::Right)
            } else {
                (1.0, Align::Left)
            };
            let end = x + way * LEADER_PX;
            p.fill_circle(Point::new(x, y), DOT_PX, color);
            p.stroke_path(
                &[Point::new(x, y), Point::new(end, y)],
                Stroke::solid(color, 1.0),
            );
            p.text(
                &self.quoted_text(value),
                Point::new(end + way * GAP_PX, y),
                TextStyle {
                    color,
                    size: self.text_px(),
                    align,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    // Places a tag clear of the taken rows
    fn place_tag<'a>(
        &self,
        taken: &mut Taken,
        pane: Rect,
        y: f64,
        (text, name): (String, Option<&'a str>),
        back: Rgba,
    ) -> Option<LevelTag<'a>> {
        if y < pane.y || y > pane.bottom() {
            return None;
        }
        let half = self.look.tag_height() / 2.0;
        let y = if self.look.labels.avoid_overlap {
            taken.place(y, half, (pane.y + half, pane.bottom() - half))
        } else {
            y
        };
        Some(LevelTag {
            y,
            text,
            name: name.filter(|n| !n.is_empty()),
            back,
        })
    }

    // The tags of one pane, each with its name beside it in the pane
    fn draw_tags(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        (scale, pane): (&Scale, Rect),
        tags: &[LevelTag<'_>],
    ) {
        let tall = self.look.tag_height();
        let half = tall / 2.0;
        let spans: Vec<(f64, f64)> = tags.iter().map(|t| (t.y - half, t.y + half)).collect();
        self.blank_labels(p, frame, scale, &spans);
        for t in tags {
            let ink = ink_on(t.back);
            self.tag(p, frame, t.y, &t.text, t.back, ink);
            let Some(name) = t.name else {
                continue;
            };
            let wide = p.measure_text(name, self.text_px()) + 2.0 * NAME_PAD_PX;
            let x = if self.look.axis.left {
                pane.x + GAP_PX
            } else {
                pane.right() - GAP_PX - wide
            };
            p.fill_round_rect(Rect::new(x, t.y - half, wide, tall), TAG_RADIUS, t.back);
            p.text(
                name,
                Point::new(x + NAME_PAD_PX, t.y),
                TextStyle {
                    color: ink,
                    size: self.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    /// The tags of the quote and of the values of plugins, clear of the rows in `taken`.
    pub(crate) fn draw_level_tags(&self, p: &mut dyn Painter, frame: &Frame, taken: &mut Taken) {
        let plot = frame.layout.plot;
        let mut tags = Vec::new();
        for (level, color, _, tag) in self.quote_levels() {
            if let Some(v) = level.filter(|_| tag) {
                let text = self.price_text(&frame.price, v, self.tag_decimals(&frame.price));
                let y = frame.price.y_of(v);
                tags.extend(self.place_tag(taken, plot, y, (text, None), color));
            }
        }
        for v in self.plugins_values(frame, None) {
            tags.extend(self.place_tag(taken, plot, v.y, (v.text, v.name), v.color));
        }
        self.draw_tags(p, frame, (&frame.price, plot), &tags);
        for (at, ((_, rect), scale)) in frame.layout.panes.iter().zip(&frame.panes).enumerate() {
            let taken = &mut Taken::default();
            let values = self.plugins_values(frame, Some(at)).into_iter();
            let tags: Vec<_> = values
                .filter_map(|v| self.place_tag(taken, *rect, v.y, (v.text, v.name), v.color))
                .collect();
            if !tags.is_empty() {
                self.draw_tags(p, frame, (scale, *rect), &tags);
            }
        }
    }
}

#[cfg(test)]
#[path = "levels_tests.rs"]
mod tests;
