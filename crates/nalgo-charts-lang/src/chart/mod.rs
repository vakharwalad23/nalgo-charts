//! Runs a compiled indicator over a chart's bars: one row of plot values, colors, markers and
//! backgrounds per bar, with the forming bar evaluated on a copy of the state.

mod eval;
mod sessions;
mod summary;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use nalgo_charts_time::{Date, Timestamp};

pub use sessions::{SessionDay, Sessions};
pub use summary::{
    BackgroundSummary, ChartSummary, FillSummary, HlineSummary, MarkerSummary, PlotSummary, summary,
};

use crate::bars::{Aggregator, BaseBar, SessionInfo};
use crate::indicators::{Bar, Input};
use crate::ir::{ChartIr, EdgeIr, EventIr, MarkerAtIr, Program, SeriesSource, Value};
use crate::store::{Store, StoredBar};
use crate::tree::Timeframe;
use eval::{CHART_INST, Eval, Moment, exec};
use sessions::{exchange_date, exchange_seconds};

/// A bar of the chart, as the page holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartBar {
    /// Open time.
    pub time: Timestamp,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Volume.
    pub volume: f64,
}

/// Why a program cannot run on a chart.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChartError {
    /// The program is a strategy.
    #[error("the program is a strategy, not an indicator")]
    NotAnIndicator,
}

/// A series built from the chart's bars at a longer timeframe.
#[derive(Clone, Debug)]
struct Higher {
    series: usize,
    timeframe: Timeframe,
    aggregator: Aggregator,
    // Whether the first bar it builds lacks its start, decided at the first chart bar
    drop_first: Option<bool>,
}

/// Everything a bar changes, copied to evaluate a forming bar.
#[derive(Clone, Debug)]
pub(crate) struct State {
    store: Store,
    vars: Vec<Value>,
    higher: Vec<Higher>,
    session: Option<Date>,
}

/// A compiled indicator running over one chart.
#[derive(Clone, Debug)]
pub struct ChartRunner {
    program: Arc<Program>,
    timeframe: Timeframe,
    sessions: Sessions,
    state: State,
}

impl ChartRunner {
    /// A runner for an indicator on a chart of this timeframe.
    pub fn new(
        program: Arc<Program>,
        timeframe: Timeframe,
        sessions: Sessions,
    ) -> Result<Self, ChartError> {
        if program.chart.is_none() {
            return Err(ChartError::NotAnIndicator);
        }
        let state = Self::fresh(&program);
        Ok(Self {
            program,
            timeframe,
            sessions,
            state,
        })
    }

    fn fresh(program: &Program) -> State {
        let higher = program
            .series
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, s)| s.source == SeriesSource::Instrument(0))
            .map(|(i, s)| Higher {
                series: i,
                timeframe: s.timeframe,
                aggregator: Aggregator::new(s.timeframe),
                drop_first: None,
            })
            .collect();
        State {
            store: Store::new(
                program.series.iter().map(|s| s.keep).collect(),
                program.nodes.len(),
            ),
            vars: program.vars.iter().map(|v| v.initial.clone()).collect(),
            higher,
            session: None,
        }
    }

    fn chart(&self) -> Option<&ChartIr> {
        self.program.chart.as_ref()
    }

    /// Numbers per bar in a row: each plot's value and color, each fill's two edges and color,
    /// each marker's position and color, each background's color.
    pub fn width(&self) -> usize {
        self.chart().map_or(0, row_width)
    }

    /// Replaces the session table; the next full run uses it.
    pub fn set_sessions(&mut self, sessions: Sessions) {
        self.sessions = sessions;
    }

    /// Forgets every bar.
    pub fn reset(&mut self) {
        self.state = Self::fresh(&self.program);
    }

    /// Runs from the start: the first `closed` bars close, the rest are evaluated as forming.
    pub fn run(&mut self, bars: &[ChartBar], closed: usize) -> Vec<f64> {
        self.reset();
        let mut out = Vec::with_capacity(bars.len() * self.width());
        for (i, bar) in bars.iter().enumerate() {
            if i < closed {
                self.push_closed(bar, &mut out);
            } else {
                self.eval_forming(bar, &mut out);
            }
        }
        out
    }

    /// Closes a bar and appends its row.
    pub fn push_closed(&mut self, bar: &ChartBar, out: &mut Vec<f64>) {
        let program = Arc::clone(&self.program);
        let moment = advance(
            &program,
            &self.sessions,
            self.timeframe,
            &mut self.state,
            bar,
        );
        row(&program, &self.state, moment, bar, out);
    }

    /// Appends the row of a forming bar without keeping anything it changed.
    pub fn eval_forming(&self, bar: &ChartBar, out: &mut Vec<f64>) {
        let mut copy = self.state.clone();
        let moment = advance(
            &self.program,
            &self.sessions,
            self.timeframe,
            &mut copy,
            bar,
        );
        row(&self.program, &copy, moment, bar, out);
    }
}

fn row_width(c: &ChartIr) -> usize {
    c.plots.len() * 2 + c.fills.len() * 3 + c.markers.len() * 2 + c.backgrounds.len()
}

// A bar's open and close: intraday bars end a timeframe later or at the close, longer bars
// span the session
fn span(timeframe: Timeframe, bar: &ChartBar, s: &SessionInfo) -> (Timestamp, Timestamp) {
    match timeframe.intraday_seconds() {
        Some(len) => (
            bar.time,
            bar.time
                .saturating_add(nalgo_charts_time::SignedDuration::from_secs(len))
                .min(s.close)
                .max(bar.time),
        ),
        None => (s.open, s.close),
    }
}

fn stored(b: &BaseBar, s: &SessionInfo) -> StoredBar {
    StoredBar {
        bar: Bar {
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
            oi: b.oi,
            session: s.date,
            open_offset: (b.start - s.open).as_secs(),
            close_offset: (b.end - s.open).as_secs(),
            start: b.start.as_second(),
        },
        time: exchange_seconds(b.start),
    }
}

// A longer series starting mid-bucket would build its first bar from part of the bucket
fn starts_partway(h: &Higher, start: Timestamp, s: &SessionInfo, sessions: &Sessions) -> bool {
    let into = (start - s.open).as_secs();
    match h.timeframe {
        Timeframe::Tick => false,
        Timeframe::Minutes { .. } | Timeframe::Hours { .. } => {
            let len = h.timeframe.intraday_seconds().unwrap_or(60).max(1);
            into.rem_euclid(len) != 0
        }
        Timeframe::Day => into > 0,
        Timeframe::Week => {
            into > 0 || sessions.previous_date(s.date).iso_week() == s.date.iso_week()
        }
        Timeframe::Month => {
            let previous = sessions.previous_date(s.date);
            into > 0 || (previous.month() == s.date.month() && previous.year() == s.date.year())
        }
    }
}

// Closes one chart bar: the chart series, the longer series it completes, the nodes, then the
// `on bar` rules in series order
fn advance(
    program: &Program,
    sessions: &Sessions,
    timeframe: Timeframe,
    state: &mut State,
    bar: &ChartBar,
) -> Moment {
    let date = exchange_date(bar.time);
    let info = sessions.info(date);
    if state.session != Some(date) {
        state.session = Some(date);
        for (slot, def) in state.vars.iter_mut().zip(&program.vars) {
            if def.daily {
                *slot = def.initial.clone();
            }
        }
    }
    let (start, end) = span(timeframe, bar, &info);
    let base = BaseBar {
        start,
        end,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
        oi: None,
    };
    state.store.push(0, CHART_INST, stored(&base, &info));
    let mut closed = vec![0];
    for h in &mut state.higher {
        let drop = match h.drop_first {
            Some(d) => d,
            None => {
                let d = starts_partway(h, start, &info, sessions);
                h.drop_first = Some(d);
                d
            }
        };
        let mut built = h.aggregator.push(&base, &info);
        if drop && !built.is_empty() {
            built.remove(0);
            h.drop_first = Some(false);
        }
        for b in built {
            let s = sessions.info(b.session);
            state.store.push(h.series, CHART_INST, stored(&b.bar, &s));
            if !closed.contains(&h.series) {
                closed.push(h.series);
            }
        }
    }
    closed.sort_unstable();
    let moment = Moment {
        end,
        open: info.open,
        close: info.close,
        date,
    };
    update_nodes(program, state, moment, &closed);
    for s in &closed {
        for rule in &program.rules {
            if rule.event != EventIr::Bar(*s) {
                continue;
            }
            let guard = rule.guard.as_ref().is_none_or(|g| {
                Eval {
                    store: &state.store,
                    vars: &state.vars,
                    at: moment,
                    slots: Vec::new(),
                }
                .eval(g)
                .truthy()
            });
            if guard {
                exec(state, moment, &rule.body, &[]);
            }
        }
    }
    moment
}

fn update_nodes(program: &Program, state: &mut State, moment: Moment, closed: &[usize]) {
    for (n, def) in program.nodes.iter().enumerate() {
        if !def.triggers.iter().any(|t| closed.contains(t)) {
            continue;
        }
        let values: Vec<Value> = {
            let e = Eval {
                store: &state.store,
                vars: &state.vars,
                at: moment,
                slots: Vec::new(),
            };
            def.inputs.iter().map(|x| e.eval(x)).collect()
        };
        let bar = def
            .bars
            .and_then(|s| state.store.last(s, CHART_INST))
            .map(|b| b.bar);
        if let Some(node) = state.store.node_mut(n, None, def) {
            let input = Input {
                values: &values,
                bar: bar.as_ref(),
            };
            node.indicator.update(&input, &mut node.out);
        }
    }
}

fn number(v: &Value) -> f64 {
    v.num().unwrap_or(f64::NAN)
}

fn color(v: &Value) -> f64 {
    match v {
        Value::Color(c) => f64::from(*c),
        _ => f64::NAN,
    }
}

fn row(program: &Program, state: &State, at: Moment, bar: &ChartBar, out: &mut Vec<f64>) {
    let Some(chart) = program.chart.as_ref() else {
        return;
    };
    let e = Eval {
        store: &state.store,
        vars: &state.vars,
        at,
        slots: Vec::new(),
    };
    let first = out.len();
    for p in &chart.plots {
        out.push(number(&e.eval(&p.value)));
        out.push(color(&e.eval(&p.color)));
    }
    for f in &chart.fills {
        for edge in [&f.from, &f.to] {
            out.push(match edge {
                EdgeIr::Plot(p) => out.get(first + p * 2).copied().unwrap_or(f64::NAN),
                EdgeIr::Hline(h) => chart.hlines.get(*h).map_or(f64::NAN, |h| h.value),
                EdgeIr::Value(x) => number(&e.eval(x)),
            });
        }
        out.push(color(&e.eval(&f.color)));
    }
    for m in &chart.markers {
        let y = if e.eval(&m.condition).truthy() {
            match &m.at {
                MarkerAtIr::Above => bar.high,
                MarkerAtIr::Below => bar.low,
                MarkerAtIr::Value(x) => number(&e.eval(x)),
            }
        } else {
            f64::NAN
        };
        out.push(y);
        out.push(color(&e.eval(&m.color)));
    }
    for b in &chart.backgrounds {
        out.push(if e.eval(&b.condition).truthy() {
            color(&e.eval(&b.color))
        } else {
            f64::NAN
        });
    }
}
