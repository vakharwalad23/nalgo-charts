//! Other symbols' closes as lines on the price pane, aligned to the main bars as of each bar's
//! time and rebased onto the main series at the first visible bar they share: a plugin of
//! nalgo-charts.
//!
//! ```
//! use nalgo_charts_compare::{CompareChart, Compares};
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_core::paint::Rgba;
//!
//! let mut chart = Chart::new("1m", 60_000).with(Compares::default());
//! let bars = []; // the other symbol's bars
//! chart.set_compare("other", "OTHER", Rgba::rgb(40, 120, 220), &bars);
//! ```

use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Chart, Frame};
use nalgo_charts_core::number::percent_change;
use nalgo_charts_core::order::sort_by_key;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rgba, Stroke, TextStyle};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};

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

/// The compare plugin: up to `MAX_COMPARES` other symbols over the bars.
#[derive(Clone, Debug, Default)]
pub struct Compares {
    series: Vec<Compare>,
}

/// What a chart with compares can do. A chart without the plugin takes none.
pub trait CompareChart {
    /// Adds or replaces the compare series `id`; false for an empty or long id, a full chart or
    /// bars without a usable close.
    fn set_compare(&mut self, id: &str, label: &str, color: Rgba, bars: &[Bar]) -> bool;

    /// Removes the compare series `id`; false when there was none.
    fn remove_compare(&mut self, id: &str) -> bool;

    /// A trade on the compare series `id`: updates its last close inside the bar's period, or
    /// opens the next bar on the same grid. False when nothing changed.
    fn compare_tick(&mut self, id: &str, at_ms: i64, close: f64) -> bool;

    /// The compare series, in the order they were added.
    fn compares(&self) -> &[Compare];
}

impl CompareChart for Chart {
    fn set_compare(&mut self, id: &str, label: &str, color: Rgba, bars: &[Bar]) -> bool {
        self.with_plugin(|held: &mut Compares, chart| {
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
            let exists = held.series.iter().any(|c| c.id == id);
            if !exists && held.series.len() >= MAX_COMPARES {
                return false;
            }
            let series = Compare {
                id: id.to_owned(),
                label: label.chars().take(MAX_COMPARE_LABEL).collect(),
                color,
                points,
            };
            chart.touch();
            match held.series.iter_mut().find(|c| c.id == id) {
                Some(slot) => *slot = series,
                None => held.series.push(series),
            }
            true
        })
        .unwrap_or(false)
    }

    fn remove_compare(&mut self, id: &str) -> bool {
        self.with_plugin(|held: &mut Compares, chart| {
            let before = held.series.len();
            held.series.retain(|c| c.id != id);
            let removed = held.series.len() < before;
            if removed {
                chart.touch();
            }
            removed
        })
        .unwrap_or(false)
    }

    fn compare_tick(&mut self, id: &str, at_ms: i64, close: f64) -> bool {
        self.with_plugin(|held: &mut Compares, chart| {
            let Some(series) = held.series.iter_mut().find(|c| c.id == id) else {
                return false;
            };
            if !close.is_finite() {
                return false;
            }
            match series.points.last_mut() {
                Some(last) => match chart.bars().open_after(last.0, at_ms) {
                    None => return false,
                    Some(open) if open == last.0 => last.1 = close,
                    Some(open) => series.points.push((open, close)),
                },
                None => series.points.push((at_ms, close)),
            }
            chart.touch();
            true
        })
        .unwrap_or(false)
    }

    fn compares(&self) -> &[Compare] {
        self.plugin::<Compares>().map_or(&[], |c| &c.series)
    }
}

impl Plugin for Compares {
    fn id(&self) -> &'static str {
        "compare"
    }

    fn hooks(&self) -> Hooks {
        Hooks::PAINT | Hooks::RANGE | Hooks::LEGEND
    }

    fn rank(&self) -> u8 {
        rank::COMPARE
    }

    fn range(
        &self,
        chart: &Chart,
        (visible_from, _): (usize, usize),
        (from, to): (usize, usize),
    ) -> Option<(f64, f64)> {
        self.series
            .iter()
            .flat_map(|c| compare_line(chart, c, (visible_from, to)))
            .filter(|&(i, _)| i >= from)
            .fold(None, |acc, (_, v)| match acc {
                None => Some((v, v)),
                Some((lo, hi)) => Some((f64::min(lo, v), f64::max(hi, v))),
            })
    }

    fn legend_rows(&self, _: &Chart) -> usize {
        self.series.len()
    }

    fn legend(
        &self,
        chart: &Chart,
        frame: &Frame,
        index: usize,
        top: f64,
        p: &mut dyn Painter,
    ) -> f64 {
        let Some((from, _)) = frame.visible else {
            return top;
        };
        let row = chart.look().legend_row();
        let mut y = top;
        for series in &self.series {
            // Rows stop at the foot of the price pane rather than run into the panes under it
            if y + row > frame.layout.plot.bottom() {
                break;
            }
            let aligned = compare_aligned(chart, series, from.min(index), index.max(from));
            let first = aligned.iter().flatten().next().copied();
            let value = aligned.last().copied().flatten();
            let change = match first.zip(value).and_then(|(a, b)| percent_change(a, b)) {
                Some(percent) => format!(" {}", chart.locale().percent(percent, 2, true)),
                None => String::new(),
            };
            let text = format!(
                "{} {}{change}",
                series.label,
                value.map_or("-".into(), |v| chart.quoted_text(v))
            );
            p.text(
                &text,
                Point::new(frame.layout.plot.x + 8.0, y),
                TextStyle {
                    color: series.color,
                    size: chart.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Top,
                },
            );
            y += row;
        }
        y
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        if place != Place::OverBars || !frame.layer.base() {
            return;
        }
        let Some(visible) = frame.visible else {
            return;
        };
        for series in &self.series {
            let points: Vec<Point> = compare_line(chart, series, visible)
                .into_iter()
                .map(|(i, v)| {
                    let x = chart.x_at(frame, i as f64);
                    Point::new(x, frame.price.y_of(v))
                })
                .collect();
            if points.len() >= 2 {
                p.stroke_path(&points, Stroke::solid(series.color, COMPARE_STROKE));
            }
        }
    }
}

/// The compare's close as of each main bar from `from` to `to`, `None` before its first bar.
fn compare_aligned(chart: &Chart, series: &Compare, from: usize, to: usize) -> Vec<Option<f64>> {
    let Some(start) = chart.bars().get(from).map(|b| b.time) else {
        return Vec::new();
    };
    let mut next = series.points.partition_point(|p| p.0 <= start);
    (from..=to)
        .map_while(|i| chart.bars().get(i))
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
fn compare_line(chart: &Chart, series: &Compare, (from, to): (usize, usize)) -> Vec<(usize, f64)> {
    let aligned = compare_aligned(chart, series, from, to);
    let Some((k, base)) = aligned
        .iter()
        .enumerate()
        .find_map(|(k, v)| v.map(|v| (k, v)))
    else {
        return Vec::new();
    };
    let Some(anchor) = chart.bars().get(from + k).map(|b| b.close) else {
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

#[cfg(test)]
mod tests;
