//! Renko: bricks of one size in place of time bars. A brick is added each time the close moves
//! a whole brick past the last one, two when it turns, so only price movement takes room. The
//! real bars stay aside and the bricks stand in the chart's bars, so indicators, drawings and
//! the view work on them as on any series. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_core::chart::ChartType;
//! use nalgo_charts_renko::{Renko, RenkoChart};
//!
//! let mut chart = Chart::new("1m", 60_000).with(Renko::default());
//! assert!(chart.set_chart_type(ChartType::Renko));
//! chart.tick(0, 100.0, 1.0);
//! assert!(chart.brick_size().is_some());
//! ```

use nalgo_charts_core::bars::{Bar, Bars, TickEffect};
use nalgo_charts_core::chart::{Chart, ChartType, Frame, outline};
use nalgo_charts_core::paint::{Painter, Rect, Stroke};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};
use nalgo_charts_core::trading::to_f64;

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
struct Bricks {
    source: Bars,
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

impl Bricks {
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

/// The Renko plugin: draws `ChartType::Renko`.
#[derive(Clone, Debug, Default)]
pub struct Renko {
    bricks: Option<Bricks>,
}

/// What a chart with bricks can do.
pub trait RenkoChart {
    /// The size of a brick, while the series is Renko.
    fn brick_size(&self) -> Option<f64>;
}

impl RenkoChart for Chart {
    fn brick_size(&self) -> Option<f64> {
        let bricks = self.plugin::<Renko>()?.bricks.as_ref()?;
        Some(bricks.size)
    }
}

impl Renko {
    // Lays the whole series in bricks of a size of its own
    fn lay(&mut self, chart: &Chart, source: Bars) -> Bars {
        let mut bricks = Bricks::new(source, to_f64(chart.terms().tick_size));
        let mut all = bricks.build();
        let live = bricks.live().unwrap_or_default();
        let forming = !live.is_empty();
        all.extend(live);
        let mut bars = bricks.source.bricks();
        bars.load(all, forming);
        self.bricks = Some(bricks);
        bars
    }

    fn lay_again(&mut self, chart: &mut Chart) {
        if let Some(bricks) = self.bricks.take() {
            let bars = self.lay(chart, bricks.source);
            chart.show(bars);
            chart.land_view();
        }
    }
}

impl Plugin for Renko {
    fn id(&self) -> &'static str {
        "renko"
    }

    fn hooks(&self) -> Hooks {
        Hooks::DATA | Hooks::paint(Place::Bricks)
    }

    fn rank(&self) -> u8 {
        rank::RENKO
    }

    fn held(&self) -> Option<&Bars> {
        self.bricks.as_ref().map(|b| &b.source)
    }

    fn held_mut(&mut self) -> Option<&mut Bars> {
        self.bricks.as_mut().map(|b| &mut b.source)
    }

    fn give_back(&mut self, _: &mut Chart) -> Option<Bars> {
        self.bricks.take().map(|b| b.source)
    }

    fn take(&mut self, chart: &mut Chart, bars: Bars) -> Bars {
        if chart.settings.chart_type == ChartType::Renko {
            self.lay(chart, bars)
        } else {
            bars
        }
    }

    // Adds the bricks of a trade or takes them back
    fn ticked(&mut self, chart: &mut Chart, effect: TickEffect, covered: bool) -> TickEffect {
        let Some(bricks) = &mut self.bricks else {
            return TickEffect::Ignored;
        };
        let kept = bricks.settled;
        let made = if effect == TickEffect::Opened {
            bricks.close_bar()
        } else {
            Vec::new()
        };
        // A replay shows past bricks; the new ones wait behind it
        if covered {
            return TickEffect::Ignored;
        }
        let live = bricks.live().unwrap_or_default();
        let bars = chart.bars().as_slice();
        let shown = bars.get(kept..).unwrap_or_default();
        let (Some((bar, whole)), Some((last, shown))) = (live.split_last(), shown.split_last())
        else {
            self.lay_again(chart);
            return TickEffect::Opened;
        };
        if made.is_empty() && whole == shown {
            // A real bar that opens without a brick gives the last one its time, which places
            // everything drawn after it
            if last.time != bar.time {
                chart.touch_view();
            }
            chart.show_last(*bar);
            return TickEffect::Updated;
        }
        let mut all = bars.get(..kept).unwrap_or_default().to_vec();
        all.extend(made);
        all.extend(live);
        chart.show_grown(all);
        TickEffect::Opened
    }

    fn prepended(&mut self, chart: &mut Chart, added: usize, covered: bool) -> usize {
        let Some(bricks) = self.bricks.as_mut().filter(|_| added > 0 && !covered) else {
            return 0;
        };
        // The size stays, so the bricks on screen keep their shape
        let mut all = bricks.build();
        all.extend(bricks.live().unwrap_or_default());
        chart.show_older(all)
    }

    fn catch_up(
        &mut self,
        chart: &mut Chart,
        fresh: Vec<Bar>,
        last_forming: bool,
        covered: bool,
    ) -> bool {
        let caught = |bars: &mut Bars| bars.catch_up(fresh, last_forming);
        if !self.held_mut().is_some_and(caught) {
            return false;
        }
        if !covered {
            chart.stay(|chart| self.lay_again(chart));
        }
        true
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        let Some((from, to)) = frame.visible.and_then(|v| chart.layer_bars(frame, v)) else {
            return;
        };
        let wide = (chart.view().bar_space() - BRICK_GAP_PX).max(1.0);
        let settled = chart.bars().closed();
        let bar_x = chart.bar_xs(frame);
        for i in from..=to {
            let Some(b) = chart.drawn_bar(i) else { break };
            let ink = chart.candle_ink(&b);
            let x = bar_x(i) - wide / 2.0;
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

#[cfg(test)]
mod tests;
