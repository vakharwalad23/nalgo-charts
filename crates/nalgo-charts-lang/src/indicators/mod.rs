//! The stateful functions of the language: indicators, session levels, candle patterns and
//! series operations. Each one updates once per close of its clock and writes its outputs.

mod average;
pub(crate) mod candles;
pub(crate) mod chart_patterns;
mod oscillator;
mod series_ops;
mod session;
mod trend;
mod volatility;
mod window;

#[cfg(test)]
mod tests;

use nalgo_charts_time::Date;

use crate::catalog::Func;
use crate::ir::{NodeKind, Value};

/// A closed bar as indicators see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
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
    /// Open interest, when reported.
    pub oi: Option<f64>,
    /// Exchange date of the session the bar belongs to.
    pub session: Date,
    /// Milliseconds from the session open to the bar open.
    pub open_offset: i64,
    /// Milliseconds from the session open to the bar close.
    pub close_offset: i64,
    /// Bar open time, Unix milliseconds.
    pub start: i64,
}

impl Bar {
    /// (high + low + close) / 3.
    pub fn typical(&self) -> f64 {
        (self.high + self.low + self.close) / 3.0
    }
}

/// What one update reads: input values in parameter order and the bar of a bar-reading function.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    /// Values of the node's inputs.
    pub values: &'a [Value],
    /// The bar, for functions of a whole series.
    pub bar: Option<&'a Bar>,
}

impl Input<'_> {
    fn num(&self, i: usize) -> Option<f64> {
        self.values.get(i).and_then(Value::num)
    }

    fn flag(&self, i: usize) -> bool {
        self.values.get(i).is_some_and(Value::truthy)
    }
}

/// A stateful function.
pub trait Indicator: Send + Sync + std::fmt::Debug + BoxedClone {
    /// Takes one update and writes every output; an output not yet available is `na`.
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]);
}

/// Copies an indicator's state, so a chart can evaluate a forming bar and roll it back.
pub trait BoxedClone {
    /// A copy of the state.
    fn boxed_clone(&self) -> Box<dyn Indicator>;
}

impl<T: Indicator + Clone + 'static> BoxedClone for T {
    fn boxed_clone(&self) -> Box<dyn Indicator> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Indicator> {
    fn clone(&self) -> Self {
        self.as_ref().boxed_clone()
    }
}

fn set(out: &mut [Value], i: usize, value: Option<f64>) {
    if let Some(slot) = out.get_mut(i) {
        *slot = value
            .filter(|v| v.is_finite())
            .map_or(Value::Na, Value::Num);
    }
}

fn set_bool(out: &mut [Value], i: usize, value: Option<bool>) {
    if let Some(slot) = out.get_mut(i) {
        *slot = value.map_or(Value::Na, Value::Bool);
    }
}

/// A fresh state for a node.
pub fn build(kind: &NodeKind) -> Box<dyn Indicator> {
    let (func, consts, choices) = match kind {
        NodeKind::History(n) => return Box::new(series_ops::History::new(*n)),
        NodeKind::Func {
            func,
            consts,
            choices,
        } => (*func, consts.as_slice(), choices.as_slice()),
    };
    let n = |i: usize| consts.get(i).copied().unwrap_or(1.0).max(0.0) as usize;
    let c = |i: usize| consts.get(i).copied().unwrap_or(0.0);
    match func {
        Func::Sma => Box::new(average::SmaNode::new(n(0))),
        Func::Ema => Box::new(average::Nested::new(n(0), 1, true)),
        Func::Rma => Box::new(average::Nested::new(n(0), 1, false)),
        Func::Dema => Box::new(average::Nested::new(n(0), 2, true)),
        Func::Tema => Box::new(average::Nested::new(n(0), 3, true)),
        Func::Wma => Box::new(average::WmaNode::new(n(0))),
        Func::Hma => Box::new(average::Hma::new(n(0))),
        Func::Vwma => Box::new(average::Vwma::new(n(0))),
        Func::Rsi => Box::new(oscillator::Rsi::new(n(0))),
        Func::Macd => Box::new(oscillator::Macd::new(n(0), n(1), n(2))),
        Func::Stoch => Box::new(oscillator::Stoch::new(n(0), n(1), n(2))),
        Func::StochRsi => Box::new(oscillator::StochRsi::new(n(0), n(1), n(2), n(3))),
        Func::Cci => Box::new(oscillator::Cci::new(n(0))),
        Func::Roc => Box::new(series_ops::Change::new(n(0), series_ops::ChangeKind::Ratio)),
        Func::Mom | Func::Change => Box::new(series_ops::Change::new(
            n(0),
            series_ops::ChangeKind::Difference,
        )),
        Func::ChangePct => Box::new(series_ops::Change::new(n(0), series_ops::ChangeKind::Ratio)),
        Func::Willr => Box::new(oscillator::Willr::new(n(0))),
        Func::Mfi => Box::new(oscillator::Mfi::new(n(0))),
        Func::Adx => Box::new(oscillator::Adx::new(n(0))),
        Func::Aroon => Box::new(oscillator::Aroon::new(n(0))),
        Func::Atr => Box::new(volatility::Atr::new(n(0), false)),
        Func::Natr => Box::new(volatility::Atr::new(n(0), true)),
        Func::Tr => Box::new(volatility::TrueRange::default()),
        Func::Stdev => Box::new(volatility::Deviation::new(n(0), false)),
        Func::Variance => Box::new(volatility::Deviation::new(n(0), true)),
        Func::Bbands => Box::new(volatility::Bbands::new(n(0), c(1))),
        Func::Keltner => Box::new(volatility::Keltner::new(n(0), c(1), n(2))),
        Func::Donchian => Box::new(volatility::Donchian::new(n(0))),
        Func::Supertrend => Box::new(trend::Supertrend::new(n(0), c(1))),
        Func::Psar => Box::new(trend::Psar::new(c(0), c(1), c(2))),
        Func::Ichimoku => Box::new(trend::Ichimoku::new(n(0), n(1), n(2))),
        Func::Linreg => Box::new(trend::Linreg::new(n(0), false)),
        Func::LinregSlope => Box::new(trend::Linreg::new(n(0), true)),
        Func::Vwap => Box::new(session::Vwap::default()),
        Func::Obv => Box::new(session::Obv::default()),
        Func::Ad => Box::new(session::Ad::default()),
        Func::Cmf => Box::new(session::Cmf::new(n(0))),
        Func::Pivots => Box::new(session::Pivots::new(
            choices.first().map_or("classic", String::as_str),
        )),
        Func::SessionOpen
        | Func::SessionHigh
        | Func::SessionLow
        | Func::PrevSessionOpen
        | Func::PrevSessionHigh
        | Func::PrevSessionLow
        | Func::PrevSessionClose
        | Func::GapPct => Box::new(session::Levels::new(func)),
        Func::RangeHigh => Box::new(session::Range::new(c(0) as i64 * 1_000, true)),
        Func::RangeLow => Box::new(session::Range::new(c(0) as i64 * 1_000, false)),
        Func::Ha => Box::new(candles::HeikinAshi::default()),
        Func::Doji
        | Func::Hammer
        | Func::InvertedHammer
        | Func::ShootingStar
        | Func::HangingMan
        | Func::BullishEngulfing
        | Func::BearishEngulfing
        | Func::BullishHarami
        | Func::BearishHarami
        | Func::InsideBar
        | Func::OutsideBar
        | Func::Marubozu
        | Func::MorningStar
        | Func::EveningStar
        | Func::ThreeWhiteSoldiers
        | Func::ThreeBlackCrows
        | Func::DragonflyDoji
        | Func::GravestoneDoji
        | Func::SpinningTop
        | Func::PiercingLine
        | Func::DarkCloudCover
        | Func::TweezerTop
        | Func::TweezerBottom
        | Func::BullishKicker
        | Func::BearishKicker
        | Func::ThreeInsideUp
        | Func::ThreeInsideDown
        | Func::ThreeOutsideUp
        | Func::ThreeOutsideDown => Box::new(candles::Pattern::new(func, choices)),
        Func::ChartPattern => Box::new(chart_patterns::ChartPattern::new(choices, consts)),
        Func::CrossesAbove | Func::CrossesBelow | Func::Crosses => {
            Box::new(series_ops::Cross::new(func))
        }
        Func::Rising => Box::new(series_ops::Monotone::new(n(0), true)),
        Func::Falling => Box::new(series_ops::Monotone::new(n(0), false)),
        Func::Highest => Box::new(series_ops::Extreme::new(n(0), true)),
        Func::Lowest => Box::new(series_ops::Extreme::new(n(0), false)),
        Func::BarsSince => Box::new(series_ops::BarsSince::default()),
        Func::Count => Box::new(series_ops::Count::new(n(0))),
        Func::Sum => Box::new(series_ops::Sum::new(n(0))),
        Func::ValueWhen => Box::new(series_ops::ValueWhen::new(n(0))),
        Func::Cum => Box::new(series_ops::Cum::default()),
        Func::Correlation => Box::new(series_ops::Correlation::new(n(0))),
        Func::Zscore => Box::new(volatility::Zscore::new(n(0))),
        _ => Box::new(series_ops::Unsupported),
    }
}
