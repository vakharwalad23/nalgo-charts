//! The seam indicator engines plug into. An engine turns a text into a runner and a plan of what
//! it draws; the chart keeps the rows, so an engine linked in and one loaded on demand look the
//! same to it.

use std::fmt::Debug;

use super::plan::Plan;
use nalgo_charts_time::Zone;

use nalgo_charts_core::bars::Bar;

/// Why an indicator cannot run on the chart.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IndicatorError {
    /// The chart's timeframe is not one the engine reads, such as `5m` or `1d`.
    #[error("the chart timeframe {0} is not readable")]
    Timeframe(String),
    /// The text has errors, as a JSON array of the engine's diagnostics.
    #[error("the indicator has errors")]
    Invalid(String),
    /// The inputs are not a JSON object.
    #[error("the indicator inputs are not readable")]
    Inputs,
    /// The text is a strategy.
    #[error("the text is a strategy, not an indicator")]
    NotAnIndicator,
    /// No engine is loaded, or the loaded one failed.
    #[error("the indicator engine is not available")]
    Unavailable,
}

/// A compiled indicator: what it draws and the runner that computes it.
#[derive(Debug)]
pub struct Compiled {
    /// What it draws.
    pub plan: Plan,
    /// Computes its rows.
    pub runner: Box<dyn IndicatorRunner>,
}

/// Compiles indicators for a chart.
pub trait IndicatorEngine: Debug + Send + Sync {
    /// Compiles a text for a chart of `timeframe` (`1m`, `5m`, `1h`, `1d`) with its input values
    /// as a JSON object, empty for none.
    fn compile(
        &self,
        text: &str,
        timeframe: &str,
        inputs: &str,
    ) -> Result<Compiled, IndicatorError>;
}

/// Computes one indicator's rows, one of `Plan::width` numbers per bar; a missing value is NaN.
pub trait IndicatorRunner: Debug + Send {
    /// Sets the trading sessions from open and close times in milliseconds and the exchange's time
    /// zone, which dates them; the next `run` uses them.
    fn set_sessions(&mut self, sessions: &[(i64, i64)], zone: &Zone);

    /// Starts over and appends a row per bar: the first `closed` bars close, the rest form.
    fn run(&mut self, bars: &[Bar], closed: usize, rows: &mut Vec<f64>);

    /// Closes a bar and appends its row.
    fn push_closed(&mut self, bar: &Bar, rows: &mut Vec<f64>);

    /// Appends the row of a forming bar, leaving the state as it was.
    fn eval_forming(&mut self, bar: &Bar, rows: &mut Vec<f64>);

    /// A second runner of the same indicator and sessions that has taken no bar, to work through
    /// a longer history while this one keeps up with ticks; `None` when the engine cannot.
    fn again(&self) -> Option<Box<dyn IndicatorRunner>>;
}

/// Stands in where no engine is linked or loaded: every indicator is refused.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoEngine;

impl IndicatorEngine for NoEngine {
    fn compile(&self, _: &str, _: &str, _: &str) -> Result<Compiled, IndicatorError> {
        Err(IndicatorError::Unavailable)
    }
}
