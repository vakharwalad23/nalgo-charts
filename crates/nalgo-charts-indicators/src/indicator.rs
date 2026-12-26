//! One indicator on the chart: its plan, its runner and its rows, computed once over the loaded
//! bars, then bar by bar as ticks close and form bars.

use nalgo_charts_time::Zone;

use std::cell::Cell;

use super::engine::{IndicatorEngine, IndicatorError, IndicatorRunner};
use super::glide::RowGlide;
use super::plan::Plan;
use super::rebuild::Rebuild;
use nalgo_charts_core::bars::Bars;
use nalgo_charts_core::paint::Rgba;

/// The bars a value range was read over, and the range.
type Fitted = ((usize, usize), Option<(f64, f64)>);

/// One indicator on the chart with its rows, one row of numbers per bar.
#[derive(Debug)]
pub struct Indicator {
    // What it was compiled from, to save
    pub(super) text: Box<str>,
    pub(super) inputs: Box<str>,
    pub(super) plan: Plan,
    pub(super) runner: Box<dyn IndicatorRunner>,
    pub(super) width: usize,
    pub(super) rows: Vec<f64>,
    // Closed bars the runner has taken
    pub(super) pushed: usize,
    // Bar the first row belongs to: older bars may arrive before a run covers them
    pub(super) first: usize,
    pub(super) next: Option<Rebuild>,
    pub(super) glide: Option<RowGlide>,
    // The last range asked for over closed bars; a tick and a hover ask for the same one
    pub(super) fitted: Cell<Option<Fitted>>,
    /// Whether it is drawn and counted in the price scale.
    pub visible: bool,
    /// The user's colors for plots whose color never changes, by plot.
    pub colors: Vec<Option<Rgba>>,
}

impl Indicator {
    /// Compiles an indicator for a chart of `timeframe` (`1m`, `5m`, `1h`, `1d`) with its input
    /// values as a JSON object, empty for none.
    pub fn compile(
        engine: &dyn IndicatorEngine,
        text: &str,
        timeframe: &str,
        inputs: &str,
    ) -> Result<Self, IndicatorError> {
        let compiled = engine.compile(text, timeframe, inputs)?;
        Ok(Self {
            text: text.into(),
            inputs: inputs.into(),
            width: compiled.plan.width(),
            colors: vec![None; compiled.plan.plots.len()],
            plan: compiled.plan,
            runner: compiled.runner,
            rows: Vec::new(),
            pushed: 0,
            first: 0,
            next: None,
            glide: None,
            fitted: Cell::new(None),
            visible: true,
        })
    }

    /// What it draws, in row order.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Whether it draws over the candles rather than in a pane of its own.
    pub fn overlay(&self) -> bool {
        self.plan.overlay
    }

    /// Sets the trading sessions from open and close times in milliseconds and the exchange's time
    /// zone; call `run` after.
    pub fn set_sessions(&mut self, sessions: &[(i64, i64)], zone: &Zone) {
        self.runner.set_sessions(sessions, zone);
    }

    /// Runs over every bar from the start, as after a load.
    pub fn run(&mut self, bars: &Bars) {
        let closed = bars.closed();
        self.fitted.set(None);
        self.rows.clear();
        self.rows.reserve(bars.len() * self.width);
        self.runner.run(bars.as_slice(), closed, &mut self.rows);
        self.pushed = closed;
        self.first = 0;
        self.next = None;
        self.glide = None;
    }

    /// Catches up with bars that closed or formed since the last call; the bars before the
    /// runner's position must be the ones it already took, else `run` is the call to make.
    pub fn sync(&mut self, bars: &Bars) {
        while self.first + self.pushed < bars.closed() {
            self.rows.truncate(self.pushed * self.width);
            let Some(bar) = bars.get(self.first + self.pushed) else {
                return self.run(bars);
            };
            self.runner.push_closed(bar, &mut self.rows);
            self.pushed += 1;
        }
        self.rows.truncate(self.pushed * self.width);
        if bars.len() > self.first + self.pushed
            && let Some(bar) = bars.last()
        {
            self.runner.eval_forming(bar, &mut self.rows);
        }
    }

    /// Numbers per bar.
    pub fn width(&self) -> usize {
        self.width
    }

    /// The row of a bar.
    pub fn row(&self, bar: usize) -> Option<Row<'_>> {
        let start = bar.checked_sub(self.first)?.checked_mul(self.width)?;
        let cells = self.rows.get(start..start.checked_add(self.width)?)?;
        Some(Row {
            plan: &self.plan,
            cells,
        })
    }

    /// The color a plot is drawn in at a bar: the user's color for a fixed plot, else the row's.
    pub fn plot_color(&self, plot: usize, bar: usize) -> Option<Rgba> {
        let fixed = self.plan.plots.get(plot).and_then(|p| p.color);
        let user = self.colors.get(plot).copied().flatten();
        match (fixed, user) {
            (Some(_), Some(user)) => Some(user),
            _ => self
                .row(bar)
                .and_then(|r| r.plot(plot))
                .and_then(|(_, c)| c)
                .or(fixed),
        }
    }

    /// A plot's value at a bar, `None` when it has none there; reads no color.
    pub fn plot_value(&self, plot: usize, bar: usize) -> Option<f64> {
        if plot >= self.plan.plots.len() {
            return None;
        }
        let row = bar.checked_sub(self.first)?.checked_mul(self.width)?;
        let v = *self.rows.get(row + plot * 2)?;
        (!v.is_nan()).then_some(v)
    }

    /// Lowest and highest value it draws over a bar range, for fitting a scale.
    pub fn value_range(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        if let Some((bars, range)) = self.fitted.get()
            && bars == (from, to)
        {
            return range;
        }
        let range = self.read_range(from, to);
        // Rows of closed bars stay as they are until the next full run
        if to < self.first + self.pushed {
            self.fitted.set(Some(((from, to), range)));
        }
        range
    }

    fn read_range(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let plots = self.plan.plots.len();
        let fills = self.plan.fills.len();
        let width = self.width.max(1);
        let start = from
            .saturating_sub(self.first)
            .saturating_mul(width)
            .min(self.rows.len());
        let end = to
            .saturating_add(1)
            .saturating_sub(self.first)
            .saturating_mul(width)
            .min(self.rows.len());
        let cells = self.rows.get(start..end).unwrap_or_default();
        let fill_at = plots * 2;
        // Value cells read straight from each row: plot values at even cells from 0, fill edges
        // as the first two of each fill's three; a fill counts only where both edges and its
        // color are present, as `Row::fill` reads, and `Rgba::from_row` is `Some` exactly when
        // the color cell is a number at or above 0
        for row in cells.chunks_exact(width) {
            for p in 0..plots {
                if let Some(&v) = row.get(p * 2)
                    && v.is_finite()
                {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            for f in 0..fills {
                let at = fill_at + f * 3;
                if let Some(&[a, b, c]) = row.get(at..at + 3).and_then(|s| s.as_array())
                    && !a.is_nan()
                    && !b.is_nan()
                    && c >= 0.0
                {
                    for v in [a, b] {
                        if v.is_finite() {
                            lo = lo.min(v);
                            hi = hi.max(v);
                        }
                    }
                }
            }
        }
        if !self.overlay() {
            for h in &self.plan.hlines {
                if h.value.is_finite() {
                    lo = lo.min(h.value);
                    hi = hi.max(h.value);
                }
            }
        }
        (lo <= hi).then_some((lo, hi))
    }
}

/// One bar's numbers, read in the order the summary lists.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    plan: &'a Plan,
    cells: &'a [f64],
}

impl<'a> Row<'a> {
    pub(super) const fn new(plan: &'a Plan, cells: &'a [f64]) -> Self {
        Self { plan, cells }
    }

    pub(super) const fn cells(&self) -> &'a [f64] {
        self.cells
    }

    fn cell(&self, i: usize) -> f64 {
        self.cells.get(i).copied().unwrap_or(f64::NAN)
    }

    /// A plot's value and its color from the row, `None` when it has no value at this bar.
    pub fn plot(&self, plot: usize) -> Option<(f64, Option<Rgba>)> {
        if plot >= self.plan.plots.len() {
            return None;
        }
        let v = self.cell(plot * 2);
        (!v.is_nan()).then(|| (v, Rgba::from_row(self.cell(plot * 2 + 1))))
    }

    /// A fill's two edges and color, `None` when any is missing at this bar.
    pub fn fill(&self, fill: usize) -> Option<(f64, f64, Rgba)> {
        if fill >= self.plan.fills.len() {
            return None;
        }
        let at = self.plan.plots.len() * 2 + fill * 3;
        let (a, b) = (self.cell(at), self.cell(at + 1));
        let color = Rgba::from_row(self.cell(at + 2))?;
        (!a.is_nan() && !b.is_nan()).then_some((a, b, color))
    }

    /// A marker's position and color, `None` when it is absent at this bar.
    pub fn marker(&self, marker: usize) -> Option<(f64, Rgba)> {
        if marker >= self.plan.markers.len() {
            return None;
        }
        let at = self.plan.plots.len() * 2 + self.plan.fills.len() * 3 + marker * 2;
        let v = self.cell(at);
        let color = Rgba::from_row(self.cell(at + 1))?;
        (!v.is_nan()).then_some((v, color))
    }

    /// A background's color, `None` when it is absent at this bar.
    pub fn background(&self, background: usize) -> Option<Rgba> {
        if background >= self.plan.backgrounds.len() {
            return None;
        }
        let at = self.plan.plots.len() * 2
            + self.plan.fills.len() * 3
            + self.plan.markers.len() * 2
            + background;
        Rgba::from_row(self.cell(at))
    }
}

#[cfg(test)]
#[cfg(feature = "lang")]
mod tests {
    use super::*;
    use crate::NslEngine;
    use nalgo_charts_core::bars::{Bar, TickEffect};

    const RIBBON: &str = include_str!("../indicators/ema-ribbon.nsl");
    const RSI: &str = include_str!("../indicators/rsi-levels.nsl");
    const VWAP: &str = include_str!("../indicators/vwap.nsl");
    const MIN: i64 = 60_000;
    // 2026-10-16 03:45 UTC
    const OPEN: i64 = 1_792_122_300_000;

    fn compile(text: &str, timeframe: &str, inputs: &str) -> Result<Indicator, IndicatorError> {
        Indicator::compile(&NslEngine, text, timeframe, inputs)
    }

    fn walk(n: usize) -> Vec<Bar> {
        let mut price = 24_500.0;
        let mut seed: u64 = 7;
        (0..n)
            .map(|i| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let step = ((seed >> 33) % 21) as f64 - 10.0;
                let open = price;
                price += step;
                Bar {
                    time: OPEN + i as i64 * MIN,
                    open,
                    high: open.max(price) + 2.0,
                    low: open.min(price) - 2.0,
                    close: price,
                    volume: 100.0 + (seed % 50) as f64,
                }
            })
            .collect()
    }

    fn loaded(n: usize, forming: bool) -> Bars {
        let mut bars = Bars::new(MIN);
        bars.load(walk(n), forming);
        bars
    }

    #[test]
    fn rows_after_ticks_match_a_full_run() {
        for text in [RIBBON, RSI, VWAP] {
            let mut bars = loaded(120, true);
            let mut live = compile(text, "1m", "").unwrap();
            live.set_sessions(&[(OPEN, OPEN + 375 * MIN)], &Zone::UTC);
            live.run(&bars);
            let start = bars.last().unwrap().time;
            for k in 1..200_i64 {
                let effect = bars.tick(start + k * 17_000, 24_500.0 + (k % 13) as f64, 3.0);
                assert_ne!(effect, TickEffect::Ignored);
                live.sync(&bars);
            }
            let mut full = compile(text, "1m", "").unwrap();
            full.set_sessions(&[(OPEN, OPEN + 375 * MIN)], &Zone::UTC);
            full.run(&bars);
            assert_eq!(live.rows.len(), bars.len() * live.width());
            let same = live
                .rows
                .iter()
                .zip(&full.rows)
                .all(|(a, b)| a == b || (a.is_nan() && b.is_nan()));
            assert!(same, "incremental rows differ for {text}");
        }
    }

    #[test]
    fn the_ribbon_reads_plots_and_its_fill() {
        let bars = loaded(60, false);
        let mut ribbon = compile(RIBBON, "1m", "").unwrap();
        ribbon.run(&bars);
        assert!(ribbon.overlay());
        assert_eq!(ribbon.plan().plots.len(), 3);
        let row = ribbon.row(59).unwrap();
        let (fast, _) = row.plot(0).unwrap();
        let (_, slow_edge, color) = row.fill(0).unwrap();
        assert!((fast - bars.last().unwrap().close).abs() < 200.0);
        assert!(slow_edge.is_finite());
        assert_eq!(color.a, 255);
        assert!(row.plot(9).is_none());
        assert!(ribbon.row(60).is_none());
        let (lo, hi) = ribbon.value_range(0, 59).unwrap();
        assert!(lo <= fast && fast <= hi);
    }

    // The range as the row decoders read it, cell by cell
    fn range_by_rows(ind: &Indicator, from: usize, to: usize) -> Option<(f64, f64)> {
        let mut values = Vec::new();
        for bar in from..=to {
            let Some(row) = ind.row(bar) else { break };
            for p in 0..ind.plan.plots.len() {
                values.extend(row.plot(p).map(|(v, _)| v));
            }
            for f in 0..ind.plan.fills.len() {
                values.extend(row.fill(f).into_iter().flat_map(|(a, b, _)| [a, b]));
            }
        }
        if !ind.overlay() {
            values.extend(ind.plan.hlines.iter().map(|h| h.value));
        }
        values
            .into_iter()
            .filter(|v| v.is_finite())
            .fold(None, |acc, v| match acc {
                None => Some((v, v)),
                Some((lo, hi)) => Some((f64::min(lo, v), f64::max(hi, v))),
            })
    }

    #[test]
    fn value_ranges_match_the_row_decoders() {
        let bars = loaded(90, true);
        for text in [RIBBON, RSI, VWAP] {
            let mut ind = compile(text, "1m", "").unwrap();
            ind.set_sessions(&[(OPEN, OPEN + 375 * MIN)], &Zone::UTC);
            ind.run(&bars);
            for from in (0..95).step_by(7) {
                for to in (from..100).step_by(5) {
                    assert_eq!(
                        ind.value_range(from, to),
                        range_by_rows(&ind, from, to),
                        "{from}..={to}"
                    );
                }
            }
            for bar in 0..90 {
                for plot in 0..ind.plan.plots.len() + 1 {
                    let by_row = ind.row(bar).and_then(|r| r.plot(plot)).map(|(v, _)| v);
                    assert_eq!(ind.plot_value(plot, bar), by_row);
                }
            }
        }
    }

    #[test]
    fn a_kept_range_follows_a_new_load() {
        let mut ind = compile(RIBBON, "1m", "").unwrap();
        ind.run(&loaded(90, true));
        let before = ind.value_range(10, 40);
        assert_eq!(ind.value_range(10, 40), before);
        let mut bars = loaded(90, true);
        let raised: Vec<Bar> = bars
            .as_slice()
            .iter()
            .map(|b| Bar {
                open: b.open + 50.0,
                high: b.high + 50.0,
                low: b.low + 50.0,
                close: b.close + 50.0,
                ..*b
            })
            .collect();
        bars.load(raised, true);
        ind.run(&bars);
        assert_ne!(ind.value_range(10, 40), before);
        assert_eq!(ind.value_range(10, 40), range_by_rows(&ind, 10, 40));
    }

    #[test]
    fn pane_indicators_count_their_levels_in_the_range() {
        let bars = loaded(60, false);
        let mut rsi = compile(RSI, "1m", "").unwrap();
        rsi.run(&bars);
        assert!(!rsi.overlay());
        let (lo, hi) = rsi.value_range(0, 59).unwrap();
        let levels: Vec<f64> = rsi.plan().hlines.iter().map(|h| h.value).collect();
        assert!(levels.iter().all(|l| *l >= lo && *l <= hi));
    }

    #[test]
    fn user_colors_replace_only_fixed_plot_colors() {
        let bars = loaded(30, false);
        let mut ribbon = compile(RIBBON, "1m", "").unwrap();
        ribbon.run(&bars);
        let default = ribbon.plot_color(0, 29);
        assert!(default.is_some());
        let pick = Rgba::rgb(1, 2, 3);
        ribbon.colors[0] = Some(pick);
        let fixed = ribbon.plan().plots[0].color.is_some();
        assert_eq!(ribbon.plot_color(0, 29) == Some(pick), fixed);
    }

    #[test]
    fn errors_come_back_as_diagnostics() {
        let bad = compile("indicator \"x\"\nplot nope(", "1m", "");
        assert!(matches!(bad, Err(IndicatorError::Invalid(d)) if d.contains("\"message\"")));
        let tf = compile(RIBBON, "7q", "");
        assert!(matches!(tf, Err(IndicatorError::Timeframe(_))));
        assert!(matches!(
            compile(RIBBON, "1m", "[1]"),
            Err(IndicatorError::Inputs)
        ));
        assert!(matches!(
            Indicator::compile(&crate::NoEngine, RIBBON, "1m", ""),
            Err(IndicatorError::Unavailable)
        ));
    }
}
