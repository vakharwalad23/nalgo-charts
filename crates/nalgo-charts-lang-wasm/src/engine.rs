//! The module's work in safe Rust: compiling indicators and running them by handle.

use std::sync::Arc;

use nalgo_charts_lang::chart::{ChartBar, ChartRunner, ChartSummary, Sessions, summary};
use nalgo_charts_lang::compile::{Context, InputValues, Limits, check_text_in};
use nalgo_charts_lang::tree::Timeframe;
use nalgo_charts_lang::{Diagnostic, LANGUAGE};
use nalgo_charts_time::{Timestamp, Zone};
use serde::{Deserialize, Serialize};

/// Numbers per bar the page sends: open time in milliseconds, open, high, low, close, volume.
pub const BAR_WIDTH: usize = 6;

/// What a check or compile is told besides the text.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Input values by name.
    pub inputs: InputValues,
    /// The chart's timeframe as written after `every`, such as `5m`.
    pub timeframe: Option<String>,
}

/// What compiling a text found.
#[derive(Clone, Debug, Serialize)]
pub struct Checked {
    /// Language version.
    pub language: &'static str,
    /// `indicator` or `strategy`, when the first line reads.
    pub form: Option<&'static str>,
    /// Errors and warnings.
    pub diagnostics: Vec<Diagnostic>,
    /// What it draws, when it is an indicator without errors.
    pub summary: Option<ChartSummary>,
    /// Numbers per bar in a run's rows.
    pub width: usize,
    /// Why a compile gave no runner when the text itself has no error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refused>,
}

/// Why a chart cannot run a text that may have no error of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refused {
    /// The options are not readable JSON of the expected shape.
    Inputs,
    /// The chart's timeframe is not one the language reads.
    Timeframe,
    /// The text is a strategy.
    Strategy,
}

fn timeframe(options: &Options) -> Option<Timeframe> {
    options.timeframe.as_deref().and_then(Timeframe::from_text)
}

fn compiled(text: &str, options: &Options) -> (Checked, Option<nalgo_charts_lang::ir::Program>) {
    let context = Context {
        chart_timeframe: timeframe(options),
    };
    let (tree, c) = check_text_in(text, &options.inputs, &Limits::default(), &context);
    let summary = c
        .program
        .as_ref()
        .and_then(|p| p.chart.as_ref())
        .map(summary);
    let width = summary.as_ref().map_or(0, |s| {
        s.plots.len() * 2 + s.fills.len() * 3 + s.markers.len() * 2 + s.backgrounds.len()
    });
    let checked = Checked {
        language: LANGUAGE,
        form: tree.map(|t| t.form.word()),
        diagnostics: c.diagnostics.0,
        summary,
        width,
        refused: None,
    };
    (checked, c.program)
}

/// Chart runners by handle.
#[derive(Debug, Default)]
pub struct Engine {
    runners: Vec<Option<ChartRunner>>,
}

fn bar(row: &[f64]) -> Option<ChartBar> {
    let [time, open, high, low, close, volume] = row else {
        return None;
    };
    Some(ChartBar {
        time: Timestamp::from_ms(*time as i64)?,
        open: *open,
        high: *high,
        low: *low,
        close: *close,
        volume: *volume,
    })
}

fn bars(flat: &[f64]) -> Vec<ChartBar> {
    flat.as_chunks::<BAR_WIDTH>()
        .0
        .iter()
        .filter_map(|row| bar(row))
        .collect()
}

impl Engine {
    /// Compiles an indicator for a chart; the handle is 0 when it has errors, is a strategy, or
    /// the chart's timeframe is unreadable.
    pub fn compile(&mut self, text: &str, options: &Options) -> (u32, Checked) {
        let (mut checked, program) = compiled(text, options);
        if timeframe(options).is_none() {
            checked.refused = Some(Refused::Timeframe);
        } else if program.as_ref().is_some_and(|p| p.chart.is_none()) {
            checked.refused = Some(Refused::Strategy);
        }
        let runner = match (program, timeframe(options)) {
            (Some(p), Some(tf)) => ChartRunner::new(Arc::new(p), tf, Sessions::default()).ok(),
            _ => None,
        };
        (runner.map_or(0, |r| self.keep(r)), checked)
    }

    // Takes a free slot for a runner and gives its handle
    fn keep(&mut self, runner: ChartRunner) -> u32 {
        let slot = match self.runners.iter().position(Option::is_none) {
            Some(i) => {
                if let Some(s) = self.runners.get_mut(i) {
                    *s = Some(runner);
                }
                i
            }
            None => {
                self.runners.push(Some(runner));
                self.runners.len() - 1
            }
        };
        u32::try_from(slot + 1).unwrap_or(0)
    }

    /// A second runner of the same indicator and sessions that has taken no bar; its handle, 0
    /// for an unknown one.
    pub fn again(&mut self, handle: u32) -> u32 {
        let Some(mut runner) = self.runner(handle).map(|r| r.clone()) else {
            return 0;
        };
        runner.run(&[], 0);
        self.keep(runner)
    }

    /// Compiles with options still in JSON; options that do not read are refused.
    pub fn compile_json(&mut self, text: &str, options: &str) -> (u32, Checked) {
        match serde_json::from_str(options) {
            Ok(options) => self.compile(text, &options),
            Err(_) => {
                let (mut checked, _) = compiled(text, &Options::default());
                checked.refused = Some(Refused::Inputs);
                (0, checked)
            }
        }
    }

    fn runner(&mut self, handle: u32) -> Option<&mut ChartRunner> {
        let i = usize::try_from(handle).ok()?.checked_sub(1)?;
        self.runners.get_mut(i)?.as_mut()
    }

    /// Sets the session table from `count` pairs of open and close times in milliseconds, then the
    /// zone of the exchange as `Zone::from_numbers` reads it; false for an unknown handle or a
    /// table that does not read.
    pub fn sessions(&mut self, handle: u32, flat: &[f64], count: usize) -> bool {
        let Some((times, zone)) = flat.split_at_checked(count.saturating_mul(2)) else {
            return false;
        };
        let times: Vec<(i64, i64)> = times
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[open, close]| (*open as i64, *close as i64))
            .collect();
        match (self.runner(handle), Zone::from_numbers(zone)) {
            (Some(r), Ok(zone)) => {
                r.set_sessions(Sessions::new(zone, &times));
                true
            }
            _ => false,
        }
    }

    /// Runs over every bar; the first `closed` close, the rest are forming.
    pub fn run(&mut self, handle: u32, flat: &[f64], closed: usize) -> Option<Vec<f64>> {
        let all = bars(flat);
        Some(self.runner(handle)?.run(&all, closed))
    }

    /// Closes one bar and returns its row.
    pub fn push(&mut self, handle: u32, flat: &[f64]) -> Option<Vec<f64>> {
        let b = bar(flat)?;
        let r = self.runner(handle)?;
        let mut out = Vec::with_capacity(r.width());
        r.push_closed(&b, &mut out);
        Some(out)
    }

    /// The row of a forming bar, leaving the state as it was.
    pub fn forming(&mut self, handle: u32, flat: &[f64]) -> Option<Vec<f64>> {
        let b = bar(flat)?;
        let r = self.runner(handle)?;
        let mut out = Vec::with_capacity(r.width());
        r.eval_forming(&b, &mut out);
        Some(out)
    }

    /// Drops a runner.
    pub fn drop_runner(&mut self, handle: u32) {
        if let Some(i) = usize::try_from(handle).ok().and_then(|h| h.checked_sub(1))
            && let Some(slot) = self.runners.get_mut(i)
        {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "indicator \"t\"\ninput n = 2 min 1\nplot sma(chart.close, n) \"s\"\n";

    fn options(tf: &str) -> Options {
        Options {
            inputs: InputValues::new(),
            timeframe: Some(tf.to_owned()),
        }
    }

    fn flat(n: usize) -> Vec<f64> {
        // 2026-10-05 03:45 UTC
        let start = 1_791_172_700_000.0_f64;
        (0..n)
            .flat_map(|i| {
                let c = 100.0 + i as f64;
                [start + i as f64 * 60_000.0, c, c + 1.0, c - 1.0, c, 10.0]
            })
            .collect()
    }

    #[test]
    fn compiling_reports_the_form_and_the_rows() {
        let mut e = Engine::default();
        let (_, c) = e.compile(TEXT, &options("1m"));
        assert_eq!(c.form, Some("indicator"));
        assert_eq!(c.width, 2);
        assert_eq!(c.summary.map(|s| s.plots.len()), Some(1));
        let (_, bad) = e.compile("indicator \"t\"\nplot nope \"x\"\n", &Options::default());
        assert!(bad.diagnostics.iter().any(|d| d.code == "unknown_name"));
        assert!(bad.summary.is_none());
    }

    #[test]
    fn handles_run_push_and_form_bars() {
        let mut e = Engine::default();
        let (h, _) = e.compile(TEXT, &options("1m"));
        assert_eq!(h, 1);
        let all = flat(3);
        let rows = e.run(h, &all[..12], 2).unwrap();
        assert!(rows[0].is_nan());
        assert_eq!(rows[2], 100.5);
        let forming = e.forming(h, &all[12..]).unwrap();
        assert_eq!(forming[0], 101.5);
        assert_eq!(e.push(h, &all[12..]).unwrap(), forming);
        assert!(e.sessions(h, &[all[0], all[0] + 22_500_000.0, 0.0, 19_800.0], 1));
        assert!(!e.sessions(h, &[all[0]], 1));
        assert!(!e.sessions(h, &[0.0, 1e9], 0));
        assert!(!e.sessions(9, &[], 0));
        e.drop_runner(h);
        assert!(e.run(h, &all, 3).is_none());
        let (again, _) = e.compile(TEXT, &options("1m"));
        assert_eq!(again, 1);
    }

    #[test]
    fn strategies_and_errors_get_no_handle() {
        let mut e = Engine::default();
        assert_eq!(
            e.compile("indicator \"t\"\nplot x \"x\"\n", &options("1m"))
                .0,
            0
        );
        assert_eq!(e.compile(TEXT, &options("7x")).0, 0);
    }

    #[test]
    fn refusals_name_their_reason() {
        let mut e = Engine::default();
        let refused = |e: &mut Engine, text: &str, options: &str| {
            let (handle, checked) = e.compile_json(text, options);
            assert_eq!(handle, 0);
            checked.refused
        };
        let one_minute = r#"{"timeframe":"1m"}"#;
        assert_eq!(refused(&mut e, TEXT, "nope"), Some(Refused::Inputs));
        assert_eq!(
            refused(&mut e, TEXT, r#"{"inputs":[1],"timeframe":"1m"}"#),
            Some(Refused::Inputs)
        );
        assert_eq!(
            refused(&mut e, TEXT, r#"{"timeframe":"7x"}"#),
            Some(Refused::Timeframe)
        );
        assert_eq!(
            refused(&mut e, "indicator \"t\"\nplot x \"x\"\n", one_minute),
            None
        );
        assert_eq!(e.compile_json(TEXT, one_minute).0, 1);
    }

    #[test]
    fn a_second_runner_starts_over_and_leaves_the_first_alone() {
        let bars = |from: i64, n: i64| -> Vec<f64> {
            (from..from + n)
                .flat_map(|i| {
                    let close = 100.0 + (i % 7) as f64;
                    [
                        i as f64 * 60_000.0,
                        close,
                        close + 1.0,
                        close - 1.0,
                        close,
                        5.0,
                    ]
                })
                .collect()
        };
        let mut e = Engine::default();
        let (first, _) = e.compile_json(TEXT, r#"{"timeframe":"1m"}"#);
        let whole = e.run(first, &bars(0, 40), 40).unwrap();
        let second = e.again(first);
        assert_ne!(second, first);
        let mut slices = Vec::new();
        for bar in bars(0, 40).chunks(BAR_WIDTH) {
            slices.extend(e.push(second, bar).unwrap());
        }
        let bits = |rows: &[f64]| -> Vec<u64> { rows.iter().map(|v| v.to_bits()).collect() };
        assert_eq!(bits(&slices), bits(&whole));
        let next = bars(40, 1);
        assert_eq!(
            bits(&e.push(first, &next).unwrap()),
            bits(&e.push(second, &next).unwrap())
        );
        assert_eq!(e.again(99), 0);
    }
}
