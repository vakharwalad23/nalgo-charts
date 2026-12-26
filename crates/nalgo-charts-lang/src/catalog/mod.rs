//! Every built-in function with its signature, documentation and example. The checker reads the
//! signatures, a runner dispatches on [`Func`], and editors read the table.

mod candles;
mod codes;
mod functions;
mod language;
mod reference;
#[cfg(feature = "strategy")]
mod strategy;

pub use candles::{CANDLE_PATTERNS, CandleDirection, CandlePattern, CandleSignal, candle_pattern};
#[cfg(feature = "strategy")]
pub use codes::STRATEGY_DIAGNOSTICS;
pub use codes::{DIAGNOSTICS, DiagnosticCode};
pub use functions::FUNCTIONS;
#[cfg(feature = "strategy")]
pub use functions::STRATEGY_FUNCTIONS;
pub use language::{FunctionView, LanguageCatalog, ParamView, SyntaxEntry, indicator_language};
pub use reference::{REFERENCE_END, REFERENCE_START, reference_markdown};
#[cfg(feature = "strategy")]
pub use strategy::language;

use serde::Serialize;

/// A built-in function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Func {
    // Moving averages
    Sma,
    Ema,
    Wma,
    Rma,
    Dema,
    Tema,
    Hma,
    Vwma,
    // Oscillators
    Rsi,
    Macd,
    Stoch,
    StochRsi,
    Cci,
    Roc,
    Mom,
    Willr,
    Mfi,
    Adx,
    Aroon,
    // Volatility
    Atr,
    Tr,
    Natr,
    Stdev,
    Variance,
    Bbands,
    Keltner,
    Donchian,
    // Trend
    Supertrend,
    Psar,
    Ichimoku,
    Linreg,
    LinregSlope,
    // Volume
    Vwap,
    Obv,
    Ad,
    Cmf,
    // Levels
    Pivots,
    SessionOpen,
    SessionHigh,
    SessionLow,
    PrevSessionOpen,
    PrevSessionHigh,
    PrevSessionLow,
    PrevSessionClose,
    RangeHigh,
    RangeLow,
    GapPct,
    // Candles
    Ha,
    Doji,
    Hammer,
    InvertedHammer,
    ShootingStar,
    HangingMan,
    BullishEngulfing,
    BearishEngulfing,
    BullishHarami,
    BearishHarami,
    InsideBar,
    OutsideBar,
    Marubozu,
    MorningStar,
    EveningStar,
    ThreeWhiteSoldiers,
    ThreeBlackCrows,
    DragonflyDoji,
    GravestoneDoji,
    SpinningTop,
    PiercingLine,
    DarkCloudCover,
    TweezerTop,
    TweezerBottom,
    BullishKicker,
    BearishKicker,
    ThreeInsideUp,
    ThreeInsideDown,
    ThreeOutsideUp,
    ThreeOutsideDown,
    ChartPattern,
    // Series operations
    CrossesAbove,
    CrossesBelow,
    Crosses,
    Rising,
    Falling,
    Highest,
    Lowest,
    BarsSince,
    Count,
    Sum,
    Change,
    ChangePct,
    ValueWhen,
    Cum,
    Correlation,
    Zscore,
    // Math
    Abs,
    Min,
    Max,
    Round,
    Floor,
    Ceil,
    Sqrt,
    Log,
    Log10,
    Exp,
    Pow,
    Clamp,
    Sign,
    IsNa,
    #[cfg(feature = "strategy")]
    RoundToTick,
    // Market
    #[cfg(feature = "strategy")]
    Ltp,
    #[cfg(feature = "strategy")]
    Bid,
    #[cfg(feature = "strategy")]
    Ask,
    #[cfg(feature = "strategy")]
    BidQty,
    #[cfg(feature = "strategy")]
    AskQty,
    #[cfg(feature = "strategy")]
    Spread,
    #[cfg(feature = "strategy")]
    DayOpen,
    #[cfg(feature = "strategy")]
    DayHigh,
    #[cfg(feature = "strategy")]
    DayLow,
    #[cfg(feature = "strategy")]
    PrevClose,
    #[cfg(feature = "strategy")]
    DayVolume,
    #[cfg(feature = "strategy")]
    DayChangePct,
    #[cfg(feature = "strategy")]
    Oi,
    // Options and contracts
    #[cfg(feature = "strategy")]
    Iv,
    #[cfg(feature = "strategy")]
    Delta,
    #[cfg(feature = "strategy")]
    Gamma,
    #[cfg(feature = "strategy")]
    Theta,
    #[cfg(feature = "strategy")]
    Vega,
    #[cfg(feature = "strategy")]
    StrikeOf,
    #[cfg(feature = "strategy")]
    Expiry,
    #[cfg(feature = "strategy")]
    DaysToExpiry,
    #[cfg(feature = "strategy")]
    LotSize,
    #[cfg(feature = "strategy")]
    TickSize,
    #[cfg(feature = "strategy")]
    IsCall,
    #[cfg(feature = "strategy")]
    IsPut,
    // Time and calendar
    Now,
    Today,
    DayOfWeek,
    DayOfMonth,
    Month,
    MinutesSinceOpen,
    MinutesToClose,
    Open,
    Close,
    #[cfg(feature = "strategy")]
    IsExpiryDay,
    #[cfg(feature = "strategy")]
    IsMonthEnd,
    #[cfg(feature = "strategy")]
    IsWeekEnd,
    // Positions, legs and the strategy
    #[cfg(feature = "strategy")]
    Position,
    #[cfg(feature = "strategy")]
    IsFlat,
    #[cfg(feature = "strategy")]
    IsLong,
    #[cfg(feature = "strategy")]
    IsShort,
    #[cfg(feature = "strategy")]
    AvgPrice,
    #[cfg(feature = "strategy")]
    IsOpen,
    #[cfg(feature = "strategy")]
    IsPending,
    #[cfg(feature = "strategy")]
    Qty,
    #[cfg(feature = "strategy")]
    EntryPrice,
    #[cfg(feature = "strategy")]
    ExitPrice,
    #[cfg(feature = "strategy")]
    Pnl,
    #[cfg(feature = "strategy")]
    PnlPct,
    #[cfg(feature = "strategy")]
    EntriesToday,
    #[cfg(feature = "strategy")]
    MinutesSinceEntry,
    #[cfg(feature = "strategy")]
    InstrumentOf,
    #[cfg(feature = "strategy")]
    StopPrice,
    #[cfg(feature = "strategy")]
    TargetPrice,
    #[cfg(feature = "strategy")]
    OpenLegs,
    #[cfg(feature = "strategy")]
    TradesToday,
    #[cfg(feature = "strategy")]
    Mtm,
    #[cfg(feature = "strategy")]
    TotalPnl,
    #[cfg(feature = "strategy")]
    RealizedPnl,
    #[cfg(feature = "strategy")]
    StrategyCapital,
    #[cfg(feature = "strategy")]
    ConsecutiveLosses,
    #[cfg(feature = "strategy")]
    NetDelta,
    // Universes
    #[cfg(feature = "strategy")]
    Top,
    #[cfg(feature = "strategy")]
    Bottom,
    #[cfg(feature = "strategy")]
    Held,
    #[cfg(feature = "strategy")]
    Size,
    #[cfg(feature = "strategy")]
    Member,
}

/// What a parameter accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum ParamKind {
    /// A number or percent; a series expression for stateful functions.
    Numeric,
    /// A bool; a series condition for stateful functions.
    Bool,
    /// A whole number of bars, fixed for the run (a literal or an input).
    Length,
    /// A number fixed for the run.
    Constant,
    /// A text fixed for the run.
    Choice,
    /// A duration literal.
    Duration,
    /// A series name.
    Series,
    /// An instrument, selector or loop variable.
    #[cfg(feature = "strategy")]
    Instrument,
    /// A leg name.
    #[cfg(feature = "strategy")]
    Leg,
    /// A leg or group name.
    #[cfg(feature = "strategy")]
    LegOrGroup,
    /// A group name.
    #[cfg(feature = "strategy")]
    Group,
    /// A universe or a ranked part of one.
    #[cfg(feature = "strategy")]
    Universe,
    /// Any value.
    Any,
}

/// What a function returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Returns {
    /// A number.
    Number,
    /// A percent.
    Percent,
    /// A bool.
    Bool,
    /// A time of day.
    Time,
    /// A date.
    Date,
    /// An instrument.
    #[cfg(feature = "strategy")]
    Instrument,
    /// The type of the first argument.
    SameAsFirst,
    /// The universe of the argument named `universe`.
    #[cfg(feature = "strategy")]
    Universe,
    /// Several numbers read by field.
    Record(&'static [&'static str]),
}

/// A parameter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Param {
    /// Name, usable as a named argument.
    pub name: &'static str,
    /// What it accepts.
    pub kind: ParamKind,
    /// Default number; the parameter is optional when set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<f64>,
    /// Default text of a choice; the parameter is optional when set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_text: Option<&'static str>,
    /// Allowed texts of a choice.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub choices: &'static [&'static str],
    /// Whether the parameter can be left out (with no default).
    pub optional: bool,
}

impl Param {
    /// Whether the call may leave it out.
    pub const fn can_omit(&self) -> bool {
        self.optional || self.default.is_some() || self.default_text.is_some()
    }
}

/// A function's group in the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Category {
    /// Moving averages.
    MovingAverages,
    /// Oscillators.
    Oscillators,
    /// Volatility and bands.
    Volatility,
    /// Trend.
    Trend,
    /// Volume.
    Volume,
    /// Session levels and pivots.
    Levels,
    /// Candle and chart patterns and Heikin-Ashi.
    Candles,
    /// Crossovers, highs, lows, counts.
    SeriesOps,
    /// Arithmetic.
    Math,
    /// Quotes of the day.
    #[cfg(feature = "strategy")]
    Market,
    /// Options and contract facts.
    #[cfg(feature = "strategy")]
    Options,
    /// Time and the trading calendar.
    Time,
    /// Positions, legs and strategy P&L.
    #[cfg(feature = "strategy")]
    Positions,
    /// Universes and ranking.
    #[cfg(feature = "strategy")]
    Universes,
}

impl Category {
    /// Whether its functions read what changes between bars, such as the time.
    pub(crate) const fn changes_between_bars(self) -> bool {
        match self {
            Self::Time => true,
            #[cfg(feature = "strategy")]
            Self::Market | Self::Options | Self::Positions => true,
            _ => false,
        }
    }
}

/// A built-in function's signature and documentation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FnSpec {
    /// Name as called.
    pub name: &'static str,
    /// Dispatch key.
    #[serde(skip)]
    pub func: Func,
    /// Catalog group.
    pub category: Category,
    /// Parameters in order.
    pub params: &'static [Param],
    /// Whether the last parameter repeats (`min`, `max`).
    pub variadic: bool,
    /// Return type.
    pub returns: Returns,
    /// Whether it keeps state across bars (an indicator); its series arguments set its clock.
    pub stateful: bool,
    /// Bars before the value stops being `na`, as a formula of the length parameters.
    pub warmup: &'static str,
    /// What it computes.
    pub doc: &'static str,
    /// A usage example.
    pub example: &'static str,
}

/// The function called `name`.
pub fn lookup(name: &str) -> Option<&'static FnSpec> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

/// The spec of `func`.
pub fn spec(func: Func) -> Option<&'static FnSpec> {
    FUNCTIONS.iter().find(|f| f.func == func)
}

/// Fields of a bar series.
#[rustfmt::skip]
pub const BAR_FIELDS: &[(&str, &str)] = &[
    ("open", reference_text("Open price of the bar.")),
    ("high", reference_text("Highest price of the bar.")),
    ("low", reference_text("Lowest price of the bar.")),
    ("close", reference_text("Close price of the bar.")),
    ("volume", reference_text("Traded quantity in the bar.")),
    ("oi", reference_text("Open interest at the bar close (derivatives); na when not reported.")),
    ("hl2", reference_text("(high + low) / 2.")),
    ("hlc3", reference_text("(high + low + close) / 3.")),
    ("ohlc4", reference_text("(open + high + low + close) / 4.")),
    ("time", reference_text("Time of day the bar opened, in exchange time.")),
];

/// A reference text (a document, example or warmup formula), or an empty text in a build
/// without the `docs` feature, so the browser checker carries no reference text.
pub const fn reference_text(text: &'static str) -> &'static str {
    if cfg!(feature = "docs") { text } else { "" }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn names_and_funcs_are_unique_and_documented() {
        let mut names = HashSet::new();
        let mut funcs = HashSet::new();
        for f in FUNCTIONS.iter() {
            assert!(names.insert(f.name), "duplicate {}", f.name);
            assert!(funcs.insert(f.func), "duplicate {:?}", f.func);
            if cfg!(feature = "docs") {
                assert!(!f.doc.is_empty() && f.doc.ends_with('.'), "{}", f.name);
                assert!(f.example.contains(f.name), "{}", f.name);
            }
            assert!(
                !crate::parser::RESERVED.contains(&f.name),
                "{} is reserved",
                f.name
            );
            let mut optional = false;
            for p in f.params {
                if p.can_omit() {
                    optional = true;
                } else {
                    assert!(!optional, "{}: required after optional", f.name);
                }
            }
        }
    }

    #[test]
    fn reference_texts_follow_the_docs_feature() {
        assert_eq!(reference_text("Text.").is_empty(), !cfg!(feature = "docs"));
        let sma = lookup("sma").map(|f| f.doc.is_empty());
        assert_eq!(sma, Some(!cfg!(feature = "docs")));
        assert_eq!(BAR_FIELDS.first().map(|(name, _)| *name), Some("open"));
    }

    #[cfg(feature = "docs")]
    #[test]
    fn examples_parse() {
        for f in FUNCTIONS.iter() {
            let text = format!("indicator \"x\"\nlet v = {}\n", f.example);
            let parsed = crate::parse(&text);
            assert!(
                !parsed.diagnostics.has_errors(),
                "{}: {:?}",
                f.name,
                parsed.diagnostics
            );
        }
    }
}
