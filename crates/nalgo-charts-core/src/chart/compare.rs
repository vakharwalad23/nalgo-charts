//! Compare series: other symbols' closes as lines on the price pane, aligned to the main bars as
//! of each bar's time and rebased onto the main series at the first visible bar they share.

use super::format::price;
use super::{Chart, Frame};
use crate::bars::Bar;
use crate::number::percent_change;
use crate::order::sort_by_key;
use crate::paint::{Align, Baseline, Painter, Point, Rgba, Stroke, TextStyle};
use crate::step::Place;

/// Most compare series a chart holds.
pub const MAX_COMPARES: usize = 4;
/// Longest compare id, in bytes.
const MAX_COMPARE_ID: usize = 64;
/// Longest compare label, in characters.
const MAX_COMPARE_LABEL: usize = 32;
/// Stroke width of a compare line.
const COMPARE_STROKE: f64 = 1.5;

/// Another symbol's closes drawn over the main series.
#[derive(Clone, Debug, PartialEq)]
pub struct Compare {
    /// Stable id the client names it by.
    pub id: String,
    /// Shown in the legend.
    pub label: String,
    /// Line colour.
    pub color: Rgba,
    // Bar open times and closes, oldest first, times strictly rising
    points: Vec<(i64, f64)>,
}

impl Compare {
    /// The closes by bar open time, oldest first.
    pub fn points(&self) -> &[(i64, f64)] {
        &self.points
    }
}

impl Chart {
    /// Adds or replaces the compare series `id`; false for an empty or long id, a full chart or
    /// bars without a usable close.
    pub fn set_compare(&mut self, id: &str, label: &str, color: Rgba, bars: &[Bar]) -> bool {
        if id.is_empty() || id.len() > MAX_COMPARE_ID {
            return false;
        }
        let mut points: Vec<(i64, f64)> = bars
            .iter()
            .filter(|b| b.close.is_finite())
            .map(|b| (b.time, b.close))
            .collect();
        sort_by_key(&mut points, |p| p.0);
        // A repeated time keeps the later bar, as the main bars do
        points.reverse();
        points.dedup_by_key(|p| p.0);
        points.reverse();
        if points.is_empty() {
            return false;
        }
        let exists = self.compares.iter().any(|c| c.id == id);
        if !exists && self.compares.len() >= MAX_COMPARES {
            return false;
        }
        let series = Compare {
            id: id.to_owned(),
            label: label.chars().take(MAX_COMPARE_LABEL).collect(),
            color,
            points,
        };
        self.touch();
        match self.compares.iter_mut().find(|c| c.id == id) {
            Some(slot) => *slot = series,
            None => self.compares.push(series),
        }
        true
    }

    /// Removes the compare series `id`; false when there was none.
    pub fn remove_compare(&mut self, id: &str) -> bool {
        let before = self.compares.len();
        self.compares.retain(|c| c.id != id);
        let removed = self.compares.len() < before;
        if removed {
            self.touch();
        }
        removed
    }

    /// A trade on the compare series `id`: updates its last close inside the bar's period, or
    /// opens the next bar on the same grid. False when nothing changed.
    pub fn compare_tick(&mut self, id: &str, at_ms: i64, close: f64) -> bool {
        let Some(series) = self.compares.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        if !close.is_finite() {
            return false;
        }
        match series.points.last_mut() {
            Some(last) => match self.bars.step().place(last.0, at_ms) {
                Place::Before => return false,
                Place::Inside => last.1 = close,
                Place::Later(open) => series.points.push((open, close)),
            },
            None => series.points.push((at_ms, close)),
        }
        self.touch();
        true
    }

    /// The compare series, in the order they were added.
    pub fn compares(&self) -> &[Compare] {
        &self.compares
    }

    /// The compare's close as of each main bar from `from` to `to`, `None` before its first bar.
    pub(crate) fn compare_aligned(
        &self,
        series: &Compare,
        from: usize,
        to: usize,
    ) -> Vec<Option<f64>> {
        let Some(start) = self.bars.get(from).map(|b| b.time) else {
            return Vec::new();
        };
        let mut next = series.points.partition_point(|p| p.0 <= start);
        (from..=to)
            .map_while(|i| self.bars.get(i))
            .map(|bar| {
                while series.points.get(next).is_some_and(|p| p.0 <= bar.time) {
                    next += 1;
                }
                next.checked_sub(1)
                    .and_then(|k| series.points.get(k))
                    .map(|p| p.1)
            })
            .collect()
    }

    /// The compare rebased onto the main closes over the visible bars: (index, price-pane value)
    /// from the first visible bar where it has a value.
    pub(crate) fn compare_line(
        &self,
        series: &Compare,
        (from, to): (usize, usize),
    ) -> Vec<(usize, f64)> {
        let aligned = self.compare_aligned(series, from, to);
        let Some((k, base)) = aligned
            .iter()
            .enumerate()
            .find_map(|(k, v)| v.map(|v| (k, v)))
        else {
            return Vec::new();
        };
        let Some(anchor) = self.bars.get(from + k).map(|b| b.close) else {
            return Vec::new();
        };
        if base == 0.0 {
            return Vec::new();
        }
        // The same percent change from the first bar; it turns over when just one is below zero
        let flip = (base < 0.0) != (anchor < 0.0);
        let rebased = |v: f64| {
            let line = anchor * v / base;
            if flip { 2.0 * anchor - line } else { line }
        };
        aligned
            .iter()
            .enumerate()
            .skip(k)
            .filter_map(|(j, v)| v.map(|v| (from + j, rebased(v))))
            .collect()
    }

    /// Lowest and highest rebased compare value over the bars from `from` to `to`, rebased at
    /// the first visible bar `visible_from`.
    pub(crate) fn compare_range(
        &self,
        visible_from: usize,
        (from, to): (usize, usize),
    ) -> Option<(f64, f64)> {
        self.compares
            .iter()
            .flat_map(|c| self.compare_line(c, (visible_from, to)))
            .filter(|&(i, _)| i >= from)
            .fold(None, |acc, (_, v)| match acc {
                None => Some((v, v)),
                Some((lo, hi)) => Some((f64::min(lo, v), f64::max(hi, v))),
            })
    }

    pub(crate) fn draw_compares(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some(visible) = frame.visible else {
            return;
        };
        for series in &self.compares {
            let points: Vec<Point> = self
                .compare_line(series, visible)
                .into_iter()
                .map(|(i, v)| {
                    let x = self.x_at(frame, i as f64);
                    Point::new(x, frame.price.y_of(v))
                })
                .collect();
            if points.len() >= 2 {
                p.stroke_path(&points, Stroke::solid(series.color, COMPARE_STROKE));
            }
        }
    }

    /// Legend rows from `top`: each label, its close at bar `index` and its change from the
    /// first visible value. Returns the next free row.
    pub(crate) fn draw_compare_legend(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        index: usize,
        top: f64,
    ) -> f64 {
        let Some((from, _)) = frame.visible else {
            return top;
        };
        let row = self.look.legend_row();
        let mut y = top;
        for series in &self.compares {
            // Rows stop at the foot of the price pane rather than run into the panes under it
            if y + row > frame.layout.plot.bottom() {
                break;
            }
            let aligned = self.compare_aligned(series, from.min(index), index.max(from));
            let first = aligned.iter().flatten().next().copied();
            let value = aligned.last().copied().flatten();
            let change = match first.zip(value).and_then(|(a, b)| percent_change(a, b)) {
                Some(percent) => {
                    let sign = if percent.is_sign_negative() { "" } else { "+" };
                    format!(" {sign}{}%", price(percent, 2))
                }
                None => String::new(),
            };
            let text = format!(
                "{} {}{change}",
                series.label,
                value.map_or("-".into(), |v| self.quoted_text(v))
            );
            p.text(
                &text,
                Point::new(frame.layout.plot.x + 8.0, y),
                TextStyle {
                    color: series.color,
                    size: self.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Top,
                },
            );
            y += row;
        }
        y
    }
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
