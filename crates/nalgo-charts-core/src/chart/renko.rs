//! Renko: bricks of one size in place of time bars. A brick is added each time the close moves
//! a whole brick past the last one, two when it turns, so only price movement takes room. The
//! real bars stay aside and the bricks stand in the chart's bars, so indicators, drawings and
//! the view work on them as on any series.

use super::{Chart, ChartType};
use crate::bars::{Bar, Bars, TickEffect};
use crate::paint::{Painter, Point, Rect, Stroke};
use crate::plugin::Change;

/// Bars the average true range behind the brick size covers.
const ATR_BARS: usize = 14;
/// Most bricks for each real bar; a series that needs more takes larger bricks.
const BRICKS_PER_BAR: usize = 3;
/// Least bricks allowed whatever the bar count.
const LEAST_CAP: usize = 200;
/// Gap between bricks, in pixels.
const BRICK_GAP_PX: f64 = 1.0;

/// The real bars behind a Renko series and where its bricks stand.
#[derive(Clone, Debug)]
pub(crate) struct Renko {
    pub(super) source: Bars,
    size: f64,
    // The last brick of the closed bars, which the forming bar's bricks go on from
    base: Option<Edge>,
    // Bricks the closed bars made, and the newest one's time
    settled: usize,
    newest: i64,
}

/// Low and high of the last brick, and the volume traded since it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Edge {
    low: f64,
    high: f64,
    volume: f64,
}

/// The average true range of the last bars, a fallback of the close range, or 0 without either.
fn average_range(bars: &[Bar]) -> f64 {
    let from = bars.len().saturating_sub(ATR_BARS);
    let ranges = (from..bars.len()).filter_map(|i| {
        let b = bars.get(i)?;
        let before = i.checked_sub(1).and_then(|j| bars.get(j));
        let (high, low) = before.map_or((b.high, b.low), |p| {
            (b.high.max(p.close), b.low.min(p.close))
        });
        Some(high - low)
    });
    let (sum, count) = ranges.fold((0.0, 0.0), |(s, n), r| (s + r, n + 1.0));
    if count > 0.0 { sum / count } else { 0.0 }
}

/// The brick size for the closed bars: their average true range on whole ticks, at least one.
fn brick_size(bars: &[Bar], tick: f64) -> f64 {
    let raw = average_range(bars);
    let last = bars.last().map_or(0.0, |b| b.close.abs());
    let raw = if raw > 0.0 { raw } else { last * 0.001 };
    if tick > 0.0 && tick.is_finite() {
        (raw / tick).round().max(1.0) * tick
    } else {
        raw.max(f64::MIN_POSITIVE)
    }
}

// Adds the bricks a bar's close makes; a first bar only sets where the bricks stand
fn lay(
    edge: Option<Edge>,
    bar: &Bar,
    (size, room): (f64, i64),
    most: usize,
    out: &mut Vec<Bar>,
) -> Option<Edge> {
    let close = bar.close;
    let Some(mut e) = edge else {
        let low = (close / size).floor() * size;
        return Some(Edge {
            low,
            high: low + size,
            volume: bar.volume,
        });
    };
    e.volume += bar.volume;
    // Bricks of one bar take its open time a millisecond apart while the bar lasts that long
    let mut k = 0;
    let slack = size * 1e-9;
    while out.len() < most {
        let (open, close) = if close >= e.high + size - slack {
            (e.high, e.high + size)
        } else if close <= e.low - size + slack {
            (e.low, e.low - size)
        } else {
            break;
        };
        out.push(Bar {
            time: bar.time + k.min(room),
            open,
            high: open.max(close),
            low: open.min(close),
            close,
            volume: std::mem::take(&mut e.volume),
        });
        e.low = open.min(close);
        e.high = open.max(close);
        k += 1;
    }
    Some(e)
}

// The unfinished brick at the end: from the last brick's near edge to the price
fn unfinished(edge: &Edge, bar: &Bar, time: i64) -> Bar {
    let open = if bar.close > edge.high {
        edge.high
    } else if bar.close < edge.low {
        edge.low
    } else {
        // Between the edges the price has made nothing yet
        bar.close
    };
    Bar {
        time,
        open,
        high: open.max(bar.close),
        low: open.min(bar.close),
        close: bar.close,
        volume: edge.volume,
    }
}

impl Renko {
    fn new(source: Bars, tick: f64) -> Self {
        let closed = source.as_slice().get(..source.closed()).unwrap_or_default();
        let size = brick_size(closed, tick);
        Self {
            source,
            size,
            base: None,
            settled: 0,
            newest: i64::MIN,
        }
    }

    // Every brick of the closed bars, larger ones when they would be too many
    fn build(&mut self) -> Vec<Bar> {
        let closed = self
            .source
            .as_slice()
            .get(..self.source.closed())
            .unwrap_or_default();
        let most = (closed.len() * BRICKS_PER_BAR).max(LEAST_CAP);
        loop {
            let mut out = Vec::new();
            let mut edge = None;
            for bar in closed {
                edge = lay(edge, bar, (self.size, self.source.room()), most, &mut out);
            }
            if out.len() < most || !self.size.is_finite() {
                self.base = edge;
                self.settled = out.len();
                self.newest = out.last().map_or(i64::MIN, |b| b.time);
                return out;
            }
            self.size *= 2.0;
        }
    }

    // The bricks of the forming bar after `settled` ones, the unfinished one last
    fn live(&self) -> Option<Vec<Bar>> {
        let bar = self.source.last()?;
        let forming = self.source.closed() < self.source.len();
        let mut out = Vec::new();
        let quiet = Bar {
            volume: 0.0,
            ..*bar
        };
        let edge = lay(
            self.base,
            if forming { bar } else { &quiet },
            (self.size, self.source.room()),
            LEAST_CAP,
            &mut out,
        )?;
        let time = out.last().map_or(bar.time, |b| b.time + 1);
        // With nothing forming it shares the last closed bar's time, which its bricks took
        let latest = bar.time.saturating_add(self.source.room());
        let time = time.max(self.newest.saturating_add(1)).min(latest);
        out.push(unfinished(&edge, bar, time));
        Some(out)
    }

    // Settles the bricks of the bar that just closed
    fn close_bar(&mut self) -> Vec<Bar> {
        let mut made = Vec::new();
        let closed = self.source.closed().checked_sub(1);
        if let Some(bar) = closed.and_then(|i| self.source.get(i)) {
            self.base = lay(
                self.base,
                bar,
                (self.size, self.source.room()),
                LEAST_CAP,
                &mut made,
            );
            self.settled += made.len();
            self.newest = made.last().map_or(self.newest, |b| b.time);
        }
        made
    }
}

impl Chart {
    /// Sets how the price series is drawn. Renko swaps the bars for bricks and any other type
    /// puts the real ones back.
    pub fn set_chart_type(&mut self, kind: ChartType) {
        if self.settings.chart_type == kind {
            return;
        }
        let was = self.settings.chart_type == ChartType::Renko;
        self.settings.chart_type = kind;
        let now = kind == ChartType::Renko;
        if was != now {
            self.stop_replay();
            self.settle_series(None);
        }
    }

    /// The size of a Renko brick, while the series is Renko.
    pub fn brick_size(&self) -> Option<f64> {
        self.renko.as_ref().map(|r| r.size)
    }

    // Takes real bars (the ones aside when `None`) and shows them as the chart type has it
    pub(super) fn settle_series(&mut self, bars: Option<Bars>) {
        self.touch();
        let aside = self.renko.take().map(|r| r.source);
        let source = bars.or(aside);
        if self.settings.chart_type == ChartType::Renko {
            let source = source.unwrap_or_else(|| self.bars.clone());
            let tick = crate::trading::to_f64(self.terms.tick_size);
            let mut renko = Renko::new(source, tick);
            let mut bricks = renko.build();
            let live = renko.live().unwrap_or_default();
            let forming = !live.is_empty();
            bricks.extend(live);
            self.bars = renko.source.bricks();
            self.bars.load(bricks, forming);
            self.renko = Some(renko);
        } else if let Some(source) = source {
            self.bars = source;
        }
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
        self.land_view();
    }

    /// Applies a trade to the bars behind the bricks and the bricks it adds or takes back.
    pub(super) fn tick_renko(&mut self, at_ms: i64, price: f64, volume: f64) -> TickEffect {
        let Some(renko) = &mut self.renko else {
            return TickEffect::Ignored;
        };
        let before = renko.source.last().map(|b| b.close);
        let effect = renko.source.tick(at_ms, price, volume);
        if effect == TickEffect::Ignored {
            return effect;
        }
        let kept = renko.settled;
        let made = if effect == TickEffect::Opened {
            renko.close_bar()
        } else {
            Vec::new()
        };
        let live = renko.live().unwrap_or_default();
        if let Some(before) = before {
            self.trade_passed(before, price);
        }
        // Replay shows past bricks; the new ones wait behind it
        if self.replay.is_some() {
            return TickEffect::Ignored;
        }
        let shown = self.bars.as_slice().get(kept..).unwrap_or_default();
        let (Some((bar, whole)), Some((_, shown))) = (live.split_last(), shown.split_last()) else {
            self.settle_series(None);
            return TickEffect::Opened;
        };
        if made.is_empty() && whole == shown {
            // A real bar that opens without a brick gives the last one its time, which places
            // everything drawn after it
            if self.bars.last().is_some_and(|b| b.time != bar.time) {
                self.touch_view();
            }
            self.bars.replace_last(*bar);
            crate::heikin_ashi::sync(&mut self.heikin_ashi, self.bars.as_slice());
            self.revision = self.revision.wrapping_add(1);
            self.bars_changed(Change::Updated);
            return TickEffect::Updated;
        }
        let (home, count) = (self.view.at_home(), self.bars.len());
        let mut bricks = self
            .bars
            .as_slice()
            .get(..kept)
            .unwrap_or_default()
            .to_vec();
        bricks.extend(made);
        bricks.extend(live);
        self.touch_view();
        self.bars.load(bricks, true);
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        for _ in count..self.bars.len() {
            self.view.on_bar_added();
            self.motion_on_open(home);
        }
        self.rerun();
        TickEffect::Opened
    }

    /// Adds older real bars behind the bricks; returns the bricks they made.
    pub(super) fn prepend_renko(&mut self, older: Vec<Bar>) -> usize {
        let Some(renko) = &mut self.renko else {
            return 0;
        };
        if renko.source.prepend(older) == 0 || self.replay.is_some() {
            return 0;
        }
        let before = self.bars.len();
        // The size stays, so the bricks on screen keep their shape
        let mut bricks = renko.build();
        bricks.extend(renko.live().unwrap_or_default());
        self.bars.load(bricks, true);
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
        self.bars.len().saturating_sub(before)
    }

    pub(super) fn draw_bricks(&self, p: &mut dyn Painter, frame: &super::Frame) {
        let Some((from, to)) = frame.visible.and_then(|v| self.layer_bars(frame, v)) else {
            return;
        };
        let wide = (self.view.bar_space() - BRICK_GAP_PX).max(1.0);
        let settled = self.bars.closed();
        for i in from..=to {
            let Some(b) = self.drawn_bar(i) else { break };
            let ink = self.candle_ink(&b);
            let x = self.bar_x(frame, i) - wide / 2.0;
            let (yo, yc) = (frame.price.y_of(b.open), frame.price.y_of(b.close));
            let (top, tall) = (yo.min(yc), (yo - yc).abs().max(1.0));
            if i < settled {
                p.fill_rect(Rect::new(x, top, wide, tall), ink.body);
                if let Some(border) = ink.border {
                    p.stroke_path(&outline(x, top, wide, tall), Stroke::solid(border, 1.0));
                }
                continue;
            }
            // The brick still being made is an outline, since the price may take it back
            p.stroke_path(&outline(x, top, wide, tall), Stroke::solid(ink.body, 1.0));
        }
    }
}

/// The closed outline of a rectangle.
pub(super) fn outline(x: f64, y: f64, w: f64, h: f64) -> [Point; 5] {
    [
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
        Point::new(x, y),
    ]
}

#[cfg(test)]
#[path = "renko_tests.rs"]
mod tests;
