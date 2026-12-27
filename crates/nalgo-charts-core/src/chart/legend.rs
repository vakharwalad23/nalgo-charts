//! The legend at the top of each pane: the bar's values, the change from the bar before, and
//! every indicator's values.

use super::{Chart, Frame};
use crate::bars::Bar;
use crate::locale::words;
use crate::number::percent_change;
use crate::paint::{Align, Baseline, Painter, Point, Rect, Rgba, TextStyle};

/// Left end and top of the legend in its pane.
const LEFT_PX: f64 = 8.0;
const TOP_PX: f64 = 6.0;
/// Gap between two values, and between a name and its value, in characters.
const GAP: f64 = 2.0;
const NAME_GAP: f64 = 1.0;
/// Width of a pane under which the bar's values take a second row.
const WRAPS_UNDER_PX: f64 = 520.0;
/// Room kept between the legend and the price axis.
const RIGHT_PX: f64 = 4.0;

// One value of the bar's row: a muted name, then the value in the bar's color
struct Part<'a> {
    name: &'a str,
    value: String,
}

impl Chart {
    fn legend_style(&self, color: Rgba) -> TextStyle {
        TextStyle {
            color,
            size: self.text_px(),
            align: Align::Left,
            baseline: Baseline::Top,
        }
    }

    /// Where the legend of the price pane ends at most; a narrow pane may wrap the bar's values.
    pub fn legend_end(&self, plot: Rect) -> f64 {
        let show = self.look.legend;
        let values = match (show.prices, show.change || show.volume) {
            (false, false) => 0,
            (true, _) if plot.width < WRAPS_UNDER_PX => 2,
            _ => 1,
        };
        let rows = values + self.plugins_legend_rows();
        plot.y + TOP_PX + rows as f64 * self.look.legend_row()
    }

    /// The bar whose values the legend shows: the one under the crosshair, else the newest.
    pub fn legend_bar(&self, frame: &Frame) -> Option<usize> {
        let index = match self.crosshair {
            Some(at) => usize::try_from(self.bar_at(frame, at.x)).ok(),
            None => self.bars.len().checked_sub(1),
        };
        index.filter(|i| *i < self.bars.len())
    }

    pub(crate) fn draw_legend(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some(i) = self.legend_bar(frame) else {
            return;
        };
        let Some(bar) = self.bars.get(i) else { return };
        let top = self.draw_bar_values(p, frame, i, bar);
        self.plugins_legend(frame, i, top, p);
    }

    fn bar_parts(&self, i: usize, bar: &Bar) -> Vec<Part<'_>> {
        let show = self.look.legend;
        let mut parts = Vec::with_capacity(6);
        if show.prices {
            for (name, value) in [
                (words::OPEN, bar.open),
                (words::HIGH, bar.high),
                (words::LOW, bar.low),
                (words::CLOSE, bar.close),
            ] {
                parts.push(Part {
                    name: self.locale.words.text(name),
                    value: self.quoted_text(value),
                });
            }
        }
        let before = i.checked_sub(1).and_then(|j| self.bars.get(j));
        if let Some(before) = before.filter(|_| show.change) {
            let change = bar.close - before.close;
            let sign = if change < 0.0 { "-" } else { "+" };
            let mut value = format!(
                "{sign}{}",
                self.locale.numbers.text(change.abs(), self.decimals())
            );
            if let Some(percent) = percent_change(before.close, bar.close) {
                value += &format!(" ({})", self.locale.percent(percent, 2, true));
            }
            parts.push(Part { name: "", value });
        }
        if show.volume {
            parts.push(Part {
                name: self.locale.words.text(words::VOLUME),
                value: self.locale.numbers.volume(bar.volume, &self.locale.words),
            });
        }
        parts
    }

    // The bar's values from the top left, onto more rows when the pane is narrow; the next row
    fn draw_bar_values(&self, p: &mut dyn Painter, frame: &Frame, i: usize, bar: &Bar) -> f64 {
        let plot = frame.layout.plot;
        let parts = self.bar_parts(i, bar);
        let mut y = plot.y + TOP_PX;
        if parts.is_empty() {
            return y;
        }
        let color = if bar.close >= bar.open {
            self.theme.up
        } else {
            self.theme.down
        };
        let one = p.measure_text("0", self.text_px());
        let row = self.look.legend_row();
        let left = plot.x + LEFT_PX;
        let mut x = left;
        for part in &parts {
            let name = part.name.chars().count() as f64 * one;
            let gap = if part.name.is_empty() {
                0.0
            } else {
                NAME_GAP * one
            };
            let wide = name + gap + p.measure_text(&part.value, self.text_px());
            if x > left && x + wide > plot.right() - RIGHT_PX {
                x = left;
                y += row;
            }
            if y + row <= plot.bottom() {
                if !part.name.is_empty() {
                    let muted = self.legend_style(self.theme.muted);
                    p.text(part.name, Point::new(x, y), muted);
                }
                p.text(
                    &part.value,
                    Point::new(x + name + gap, y),
                    self.legend_style(color),
                );
            }
            x += wide + GAP * one;
        }
        y + row
    }
}
