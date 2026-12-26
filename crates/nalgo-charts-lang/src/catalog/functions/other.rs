//! Series operations, math and time functions.

use super::{B, N, NONE, PCT, R, SAME, X, def, f, req, variadic};
use crate::catalog::Category::{Math, SeriesOps, Time};
use crate::catalog::FnSpec;
use crate::catalog::ParamKind::{Any, Bool, Constant, Length, Numeric};
use crate::catalog::{Func, Returns};

// The market a session time is of; an indicator has only its chart's
#[cfg(feature = "strategy")]
const MARKET: &[super::Param] = &[super::opt(
    "instrument",
    crate::catalog::ParamKind::Instrument,
)];
#[cfg(not(feature = "strategy"))]
const MARKET: &[super::Param] = &[];

/// The functions after the indicators, in catalog order.
#[rustfmt::skip]
pub(super) static OTHER: &[FnSpec] = &[
    // Series operations
    f("crosses_above", Func::CrossesAbove, SeriesOps, &[req("a", Numeric), req("b", Numeric)], B, true, "2",
      "a was at or below b on the previous update and is above it now.",
      "crosses_above(ema(bars.close, 9), ema(bars.close, 21))"),
    f("crosses_below", Func::CrossesBelow, SeriesOps, &[req("a", Numeric), req("b", Numeric)], B, true, "2",
      "a was at or above b on the previous update and is below it now.",
      "crosses_below(bars.close, vwap(bars))"),
    f("crosses", Func::Crosses, SeriesOps, &[req("a", Numeric), req("b", Numeric)], B, true, "2",
      "a crossed b in either direction on this update.", "crosses(rsi(bars.close), 50)"),
    f("rising", Func::Rising, SeriesOps, &[X, def("n", Length, 1.0)], B, true, "n + 1",
      "x rose on each of the last n updates.", "rising(bars.close, 3)"),
    f("falling", Func::Falling, SeriesOps, &[X, def("n", Length, 1.0)], B, true, "n + 1",
      "x fell on each of the last n updates.", "falling(bars.close, 3)"),
    f("highest", Func::Highest, SeriesOps, &[X, N], SAME, true, "n",
      "Highest x of the last n updates, this one included.", "highest(bars.high, 20)"),
    f("lowest", Func::Lowest, SeriesOps, &[X, N], SAME, true, "n",
      "Lowest x of the last n updates, this one included.", "lowest(bars.low, 20)"),
    f("bars_since", Func::BarsSince, SeriesOps, &[req("condition", Bool)], R, true, "until it first holds",
      "Updates since the condition last held (0 when it holds now); na before it ever held.",
      "bars_since(crosses_above(bars.close, vwap(bars)))"),
    f("count", Func::Count, SeriesOps, &[req("condition", Bool), N], R, true, "n",
      "How many of the last n updates the condition held.", "count(bars.close > bars.open, 5)"),
    f("sum", Func::Sum, SeriesOps, &[X, N], SAME, true, "n",
      "Sum of x over the last n updates.", "sum(bars.volume, 10)"),
    f("change", Func::Change, SeriesOps, &[X, def("n", Length, 1.0)], SAME, true, "n + 1",
      "x minus x n updates ago.", "change(bars.close)"),
    f("change_pct", Func::ChangePct, SeriesOps, &[X, def("n", Length, 1.0)], PCT, true, "n + 1",
      "Change of x over n updates as a percent of the older value.", "change_pct(daily.close, 20)"),
    f("value_when", Func::ValueWhen, SeriesOps,
      &[req("condition", Bool), X, def("k", Length, 0.0)], Returns::Number, true, "until it holds",
      "x at the kth most recent update where the condition held (0 is the latest).",
      "value_when(crosses_above(bars.close, vwap(bars)), bars.low)"),
    f("cum", Func::Cum, SeriesOps, &[X], SAME, true, "1",
      "Running sum of x since the first bar loaded.", "cum(bars.volume)"),
    f("correlation", Func::Correlation, SeriesOps, &[req("a", Numeric), req("b", Numeric), N], R, true, "n",
      "Pearson correlation of a and b over n updates, from -1 to 1.",
      "correlation(a_bars.close, b_bars.close, 50)"),
    f("zscore", Func::Zscore, SeriesOps, &[X, N], R, true, "n",
      "How many standard deviations x is from its n-bar average.", "zscore(bars.close, 20)"),
    // Math
    f("abs", Func::Abs, Math, &[X], SAME, false, NONE, "Absolute value.", "abs(change(bars.close))"),
    variadic(f("min", Func::Min, Math, &[req("a", Numeric), req("b", Numeric)], SAME, false, NONE,
      "Smallest of the values; na when any is na.", "min(bars.low, ema(bars.close, 20))")),
    variadic(f("max", Func::Max, Math, &[req("a", Numeric), req("b", Numeric)], SAME, false, NONE,
      "Largest of the values; na when any is na.", "max(peak, bars.high)")),
    f("round", Func::Round, Math, &[X, def("digits", Constant, 0.0)], SAME, false, NONE,
      "Rounds half away from zero to the given decimal digits.", "round(bars.close, 1)"),
    f("floor", Func::Floor, Math, &[X], SAME, false, NONE, "Largest whole number at or below x.", "floor(x / 50)"),
    f("ceil", Func::Ceil, Math, &[X], SAME, false, NONE, "Smallest whole number at or above x.", "ceil(x / 50)"),
    f("sqrt", Func::Sqrt, Math, &[X], R, false, NONE, "Square root; na below zero.", "sqrt(n)"),
    f("log", Func::Log, Math, &[X], R, false, NONE, "Natural logarithm; na at or below zero.", "log(bars.close)"),
    f("log10", Func::Log10, Math, &[X], R, false, NONE, "Base 10 logarithm; na at or below zero.", "log10(x)"),
    f("exp", Func::Exp, Math, &[X], R, false, NONE, "e to the power x.", "exp(x)"),
    f("pow", Func::Pow, Math, &[X, req("power", Numeric)], R, false, NONE, "x to the power given.", "pow(x, 2)"),
    f("clamp", Func::Clamp, Math, &[X, req("low", Numeric), req("high", Numeric)], SAME, false, NONE,
      "x limited to the range from low to high.", "clamp(x, 1, 10)"),
    f("sign", Func::Sign, Math, &[X], R, false, NONE, "1, 0 or -1 by the sign of x.", "sign(change(bars.close))"),
    f("is_na", Func::IsNa, Math, &[req("value", Any)], B, false, NONE,
      "Whether the value is missing.", "is_na(ema(bars.close, 200))"),
    // Time and calendar
    f("now", Func::Now, Time, &[], Returns::Time, false, NONE, "Exchange time of day now.", "now()"),
    f("today", Func::Today, Time, &[], Returns::Date, false, NONE, "Exchange date today.", "today()"),
    f("day_of_week", Func::DayOfWeek, Time, &[], R, false, NONE,
      "Weekday today, Monday 1 to Sunday 7; compare with mon to sun.", "day_of_week()"),
    f("day_of_month", Func::DayOfMonth, Time, &[], R, false, NONE, "Day of the month, from 1.", "day_of_month()"),
    f("month", Func::Month, Time, &[], R, false, NONE, "Month, January 1 to December 12.", "month()"),
    f("minutes_since_open", Func::MinutesSinceOpen, Time, MARKET, R, false, NONE,
      "Minutes since today's session open.",
      "minutes_since_open()"),
    f("minutes_to_close", Func::MinutesToClose, Time, MARKET, R, false, NONE,
      "Minutes until today's session close.", "minutes_to_close()"),
    f("open", Func::Open, Time, MARKET, Returns::Time, false, NONE,
      "Today's session open time; special sessions included.", "open()"),
    f("close", Func::Close, Time, MARKET, Returns::Time, false, NONE,
      "Today's session close time.", "close()"),
];
