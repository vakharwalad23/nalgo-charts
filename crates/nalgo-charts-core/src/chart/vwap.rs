//! The anchored average: the volume weighted average of each bar's typical price from the bar a
//! drawing is anchored to. Without any volume, as an index trades none, every bar counts alike.

use super::{Chart, Frame};
use crate::bars::Bar;
use crate::drawings::{DrawingTool, SavedDrawing};
use crate::paint::{Painter, Point};

fn typical(b: &Bar) -> f64 {
    (b.high + b.low + b.close) / 3.0
}

impl Chart {
    fn anchor_bar(&self, d: &SavedDrawing) -> Option<usize> {
        let index = self.bars.index_of_time(d.points.first()?.timestamp).round();
        (index >= 0.0 && index < self.bars.len() as f64).then_some(index as usize)
    }

    /// Where the anchor's handle sits: on the first point of the line.
    pub(super) fn vwap_anchor(&self, frame: &Frame, d: &SavedDrawing) -> Option<Point> {
        let first = d.points.first()?;
        let bar = self.anchor_bar(d).and_then(|i| self.bars.get(i));
        Some(Point::new(
            self.x_at(frame, self.bars.index_of_time(first.timestamp)),
            frame.price.y_of(bar.map_or(first.value, typical)),
        ))
    }

    // The line over the bars from `from` to `to` that lie in view
    fn vwap(&self, frame: &Frame, d: &SavedDrawing, from: usize, to: usize) -> Vec<Point> {
        let Some(anchor) = self.anchor_bar(d) else {
            return Vec::new();
        };
        let bars = self.bars.as_slice().get(anchor..=to).unwrap_or_default();
        let (mut paid, mut volume, mut sum) = (0.0, 0.0, 0.0);
        let mut out = Vec::new();
        for (k, b) in bars.iter().enumerate() {
            let price = typical(b);
            paid += price * b.volume;
            volume += b.volume;
            sum += price;
            if anchor + k >= from {
                let value = if volume > 0.0 {
                    paid / volume
                } else {
                    sum / (k + 1) as f64
                };
                let x = self.x_at(frame, (anchor + k) as f64);
                out.push(Point::new(x, frame.price.y_of(value)));
            }
        }
        out
    }

    /// The line up to the last closed bar; the newest bar's part moves with every trade and is
    /// drawn above the cached layers.
    pub(super) fn vwap_trail(&self, frame: &Frame, d: &SavedDrawing) -> Vec<Point> {
        let Some((from, to)) = frame.visible else {
            return Vec::new();
        };
        let Some(closed) = self.bars.len().checked_sub(2) else {
            return Vec::new();
        };
        self.vwap(frame, d, from.saturating_sub(1), closed.min(to + 1))
    }

    pub(super) fn draw_vwap_tails(&self, p: &mut dyn Painter, frame: &Frame) {
        let last = self.bars.len().saturating_sub(1);
        if last == 0 || frame.visible.is_none_or(|(_, to)| to < last) {
            return;
        }
        for d in self.shown_drawings() {
            if d.tool != DrawingTool::NalgoAnchoredVwap {
                continue;
            }
            let tail = self.vwap(frame, d, last - 1, last);
            if tail.len() > 1 {
                let color = d.style.color.unwrap_or(self.theme.accent);
                p.stroke_path(&tail, self.drawing_stroke(d, color));
            }
        }
    }
}

#[cfg(test)]
#[path = "vwap_tests.rs"]
mod tests;
