//! The price series in the chosen chart type: candles, hollow candles, OHLC bars, Heikin Ashi
//! candles, a close line, an area under it, or a baseline split at the first visible close.

use super::frame::Layer;
use super::{Chart, Frame};
use crate::bars::Bar;
use crate::paint::{Painter, Point, Rect, Rgba, Stroke};
use crate::plugin::Place;

/// How the price series is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartType {
    /// Filled candles.
    #[default]
    Candles,
    /// Rising candles drawn as outlines, falling ones filled.
    HollowCandles,
    /// Open, high, low and close as a bar with ticks.
    Bars,
    /// Candles of the Heikin Ashi transform; the last price stays the real close.
    HeikinAshi,
    /// A line through the closes.
    Line,
    /// A line through the closes with the area under it filled.
    Area,
    /// A line through the closes, split and filled above and below the first visible close.
    Baseline,
    /// A line through the closes that moves in steps, flat over each bar.
    StepLine,
    /// Bricks of one size, one for each move of the close by it.
    Renko,
}

/// Colors of one candle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandleInk {
    /// Body, and the wick when it has no color of its own.
    pub body: Rgba,
    /// Outline, when the look draws one.
    pub border: Option<Rgba>,
    /// Wick.
    pub wick: Rgba,
}

impl ChartType {
    /// Whether the series is a line through the closes rather than one shape per bar.
    pub const fn is_line(self) -> bool {
        matches!(
            self,
            Self::Line | Self::StepLine | Self::Area | Self::Baseline
        )
    }
}

/// Width of the close line.
const LINE_WIDTH: f64 = 2.0;
/// Opacity of the baseline fills, and of the area at the top of the pane, fading to its foot.
const FILL_ALPHA: f64 = 0.15;
const AREA_ALPHA: f64 = 0.45;

impl Chart {
    /// The bar the series draws at `i`: the Heikin Ashi bar for that type, else the real one.
    pub(crate) fn series_bar(&self, i: usize) -> Option<&Bar> {
        match self.settings.chart_type {
            ChartType::HeikinAshi => self.heikin_ashi.get(i),
            _ => self.bars.get(i),
        }
    }

    /// Low and high of what the series draws over `from..=to`: closes for the line types, the
    /// Heikin Ashi bars for that type, else the bars.
    pub(crate) fn series_range(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        match self.settings.chart_type {
            ChartType::Candles | ChartType::HollowCandles | ChartType::Bars | ChartType::Renko => {
                self.bars.range(from, to)
            }
            ChartType::HeikinAshi => fold(self.heikin_ashi.get(from..=to)?, |b| (b.low, b.high)),
            ChartType::Line | ChartType::StepLine | ChartType::Area | ChartType::Baseline => {
                fold(self.bars.as_slice().get(from..=to)?, |b| (b.close, b.close))
            }
        }
    }

    pub(crate) fn draw_series(&self, p: &mut dyn Painter, frame: &Frame) {
        match self.settings.chart_type {
            ChartType::Candles | ChartType::HeikinAshi => self.draw_candles(p, frame, false),
            ChartType::HollowCandles => self.draw_candles(p, frame, true),
            ChartType::Bars => self.draw_ohlc(p, frame),
            ChartType::Line | ChartType::StepLine | ChartType::Area | ChartType::Baseline => {
                self.draw_line(p, frame);
            }
            ChartType::Renko => self.paint_plugins(frame, Place::Bricks, p),
        }
    }

    fn bar_color(&self, b: &Bar) -> Rgba {
        if b.close > b.open {
            self.theme.up
        } else if b.close < b.open {
            self.theme.down
        } else {
            self.theme.muted
        }
    }

    /// The colors of a candle, from its own colors when it has them.
    pub fn candle_ink(&self, b: &Bar) -> CandleInk {
        let body = self.bar_color(b);
        let c = &self.look.colors;
        let (border, wick) = if b.close > b.open {
            (c.up_border, c.up_wick)
        } else if b.close < b.open {
            (c.down_border, c.down_wick)
        } else {
            (None, None)
        };
        CandleInk {
            body,
            border: border.filter(|_| self.look.borders),
            wick: wick.unwrap_or(body),
        }
    }

    // On its own, so what is painted around it does not decide how fast its loop is
    #[inline(never)]
    fn draw_candles(&self, p: &mut dyn Painter, frame: &Frame, hollow: bool) {
        let Some((from, to)) = frame.visible.and_then(|v| self.layer_bars(frame, v)) else {
            return;
        };
        let (body, wick) = (self.body_width(), self.wick_width());
        let thin = self.view.bar_space() < 3.0;
        let bar_x = self.bar_xs(frame);
        for i in from..=to {
            let Some(b) = self.drawn_series_bar(i) else {
                break;
            };
            let x = bar_x(i);
            let ink = self.candle_ink(&b);
            let line = Stroke::solid(ink.wick, wick);
            let (yh, yl) = (frame.price.y_of(b.high), frame.price.y_of(b.low));
            if thin {
                p.stroke_path(&[Point::new(x, yh), Point::new(x, yl)], line);
                continue;
            }
            let (yo, yc) = (frame.price.y_of(b.open), frame.price.y_of(b.close));
            let top = yo.min(yc);
            let h = (yo - yc).abs().max(1.0);
            // The top and foot of the wick on screen, whichever way up the scale is
            let (above, below) = (yh.min(yl), yh.max(yl));
            let left = x - body / 2.0;
            if hollow && b.close > b.open {
                // The wick stops at the outline so the body stays empty
                if self.look.wicks {
                    p.stroke_path(&[Point::new(x, above), Point::new(x, top)], line);
                    p.stroke_path(&[Point::new(x, top + h), Point::new(x, below)], line);
                }
                let edge = Stroke::solid(ink.border.unwrap_or(ink.body), wick);
                p.stroke_path(&outline(left, top, body, h), edge);
                continue;
            }
            if self.soft_bar(i) {
                // The gliding bar's edges cover device rows in part, so it moves by fractions
                if self.look.wicks {
                    let tall = below - above;
                    p.fill_rect_soft(Rect::new(x - wick / 2.0, above, wick, tall), ink.wick);
                }
                p.fill_rect_soft(Rect::new(left, top, body, h), ink.body);
            } else {
                if self.look.wicks {
                    p.stroke_path(&[Point::new(x, yh), Point::new(x, yl)], line);
                }
                p.fill_rect(Rect::new(left, top, body, h), ink.body);
            }
            if let Some(border) = ink.border.filter(|_| body > 2.0 * wick) {
                // Inside the body, so an outlined candle is no wider than a plain one
                let (half, across) = (wick / 2.0, body - wick);
                p.stroke_path(
                    &outline(left + half, top + half, across, (h - wick).max(0.0)),
                    Stroke::solid(border, wick),
                );
            }
        }
    }

    fn draw_ohlc(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some((from, to)) = frame.visible.and_then(|v| self.layer_bars(frame, v)) else {
            return;
        };
        let (tick, wick) = ((self.body_width() / 2.0).max(1.0), self.wick_width());
        let thin = self.view.bar_space() < 3.0;
        let bar_x = self.bar_xs(frame);
        for i in from..=to {
            let Some(b) = self.drawn_bar(i) else { break };
            let x = bar_x(i);
            let line = Stroke::solid(self.bar_color(&b), wick);
            let (yh, yl) = (frame.price.y_of(b.high), frame.price.y_of(b.low));
            p.stroke_path(&[Point::new(x, yh), Point::new(x, yl)], line);
            if thin {
                continue;
            }
            let (yo, yc) = (frame.price.y_of(b.open), frame.price.y_of(b.close));
            p.stroke_path(&[Point::new(x - tick, yo), Point::new(x, yo)], line);
            p.stroke_path(&[Point::new(x, yc), Point::new(x + tick, yc)], line);
        }
    }

    // Bars a line series joins in a layer: one past the screen on each side, the base up to the
    // last closed bar and the live part from it to the newest
    fn line_span(&self, frame: &Frame) -> Option<(usize, usize)> {
        let (from, to) = frame.visible?;
        let last = self.bars.len().checked_sub(1)?;
        let (from, to) = (from.saturating_sub(1), (to + 1).min(last));
        match frame.layer {
            Layer::Full | Layer::Body => Some((from, to)),
            Layer::Base => (from < last).then(|| (from, to.min(last - 1))),
            Layer::Live => (to == last).then(|| (last.saturating_sub(1), last)),
            Layer::Overlay | Layer::Top | Layer::Pointer => None,
        }
    }

    fn draw_line(&self, p: &mut dyn Painter, frame: &Frame) {
        if self.settings.chart_type == ChartType::Baseline
            && frame.layer.base()
            && let Some(base) = self.baseline_value(frame)
        {
            let (plot, y) = (frame.layout.plot, frame.price.y_of(base));
            p.stroke_path(
                &[Point::new(plot.x, y), Point::new(plot.right(), y)],
                Stroke::dashed(self.theme.muted, 1.0),
            );
        }
        let Some((from, to)) = self.line_span(frame) else {
            return;
        };
        let points: Vec<Point> = (from..=to)
            .filter_map(|i| {
                let b = self.drawn_bar(i)?;
                Some(Point::new(
                    self.x_at(frame, i as f64),
                    frame.price.y_of(b.close),
                ))
            })
            .collect();
        let accent = self.line_color();
        if let [only] = points.as_slice() {
            // A lone bar has no segment, so it shows as a dot the width of the line; a single
            // point in the base layer is only where the live segment starts
            if self.bars.len() > 1 {
                return;
            }
            let half = LINE_WIDTH;
            p.fill_rect(
                Rect::new(only.x - half, only.y - half, 2.0 * half, 2.0 * half),
                accent,
            );
            return;
        }
        if points.is_empty() {
            return;
        }
        let points = if self.settings.chart_type == ChartType::StepLine {
            stepped(&points)
        } else {
            points
        };
        match self.settings.chart_type {
            ChartType::Area => {
                let plot = frame.layout.plot;
                let color = accent.with_alpha(AREA_ALPHA);
                p.fill_fade(&points, plot.y, plot.bottom(), color);
                p.stroke_path(&points, Stroke::solid(accent, LINE_WIDTH));
            }
            ChartType::Baseline => {
                let Some(base) = self.baseline_value(frame) else {
                    p.stroke_path(&points, Stroke::solid(accent, LINE_WIDTH));
                    return;
                };
                let y = frame.price.y_of(base);
                for (run, above) in split_at(&points, y) {
                    let color = if above {
                        self.theme.up
                    } else {
                        self.theme.down
                    };
                    fill_to(p, &run, y, color.with_alpha(FILL_ALPHA));
                    p.stroke_path(&run, Stroke::solid(color, LINE_WIDTH));
                }
            }
            _ => p.stroke_path(&points, Stroke::solid(accent, LINE_WIDTH)),
        }
    }

    /// The price a baseline series splits at: the first visible close.
    pub(crate) fn baseline_value(&self, frame: &Frame) -> Option<f64> {
        let (from, _) = frame.visible?;
        self.bars.get(from).map(|b| b.close)
    }
}

// Each step holds the last close up to its bar, then moves to the bar's own
fn stepped(points: &[Point]) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len() * 2);
    for p in points {
        if let Some(last) = out.last().map(|q: &Point| q.y) {
            out.push(Point::new(p.x, last));
        }
        out.push(*p);
    }
    out
}

fn fold(bars: &[Bar], f: impl Fn(&Bar) -> (f64, f64)) -> Option<(f64, f64)> {
    bars.iter()
        .map(f)
        .reduce(|(a, b), (lo, hi)| (a.min(lo), b.max(hi)))
}

// The polygon between a polyline and a horizontal line at `y`
fn fill_to(p: &mut dyn Painter, points: &[Point], y: f64, color: Rgba) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    if points.len() < 2 {
        return;
    }
    let mut poly = Vec::with_capacity(points.len() + 2);
    poly.extend_from_slice(points);
    poly.push(Point::new(last.x, y));
    poly.push(Point::new(first.x, y));
    p.fill_path(&poly, color);
}

// Runs of a polyline on one side of the row `y` (smaller y is above), split where it crosses;
// each run carries whether it lies above
fn split_at(points: &[Point], y: f64) -> Vec<(Vec<Point>, bool)> {
    let mut runs: Vec<(Vec<Point>, bool)> = Vec::new();
    for (k, &pt) in points.iter().enumerate() {
        let above = pt.y <= y;
        if let Some((run, side)) = runs.last_mut() {
            if *side == above {
                run.push(pt);
                continue;
            }
            // Where the segment from the previous point crosses the row
            let Some(&prev) = k.checked_sub(1).and_then(|j| points.get(j)) else {
                continue;
            };
            let t = (y - prev.y) / (pt.y - prev.y);
            let cross = Point::new(prev.x + (pt.x - prev.x) * t, y);
            run.push(cross);
            runs.push((vec![cross, pt], above));
        } else {
            runs.push((vec![pt], above));
        }
    }
    runs
}

/// The closed outline of a rectangle.
pub fn outline(x: f64, y: f64, w: f64, h: f64) -> [Point; 5] {
    [
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
        Point::new(x, y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polyline_splits_where_it_crosses_the_row() {
        let pts = [
            Point::new(0.0, 10.0),
            Point::new(10.0, 30.0),
            Point::new(20.0, 40.0),
        ];
        let runs = split_at(&pts, 20.0);
        assert_eq!(runs.len(), 2);
        assert!(runs[0].1 && !runs[1].1);
        assert_eq!(runs[0].0.last(), Some(&Point::new(5.0, 20.0)));
        assert_eq!(runs[1].0, vec![Point::new(5.0, 20.0), pts[1], pts[2]]);
        assert!(split_at(&[], 1.0).is_empty());
    }
}
