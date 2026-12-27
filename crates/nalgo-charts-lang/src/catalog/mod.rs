//! Every built-in function with its signature, documentation and example. The checker reads the
//! signatures, the runtime dispatches on [`Func`], and the API serves the table to editors.

mod candles;
mod codes;
mod functions;
mod language;
mod reference;

pub use candles::{CANDLE_PATTERNS, CandleDirection, CandlePattern, CandleSignal, candle_pattern};
pub use codes::{DIAGNOSTICS, DiagnosticCode};
pub use functions::FUNCTIONS;
pub use language::{
    FunctionView, LanguageCatalog, ParamView, SyntaxEntry, indicator_language, language,
};
pub use reference::{REFERENCE_END, REFERENCE_START, reference_markdown};

use serde::Serialize;

/// A built-in function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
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
    RoundToTick,
    // Market
    Ltp,
    Bid,
    Ask,
    BidQty,
    AskQty,
    Spread,
    DayOpen,
    DayHigh,
    DayLow,
    PrevClose,
    DayVolume,
    DayChangePct,
    Oi,
    // Options and contracts
    Iv,
    Delta,
    Gamma,
    Theta,
    Vega,
    StrikeOf,
    Expiry,
    DaysToExpiry,
    LotSize,
    TickSize,
    IsCall,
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
    IsExpiryDay,
    IsMonthEnd,
    IsWeekEnd,
    // Positions, legs and the strategy
    Position,
    IsFlat,
    IsLong,
    IsShort,
    AvgPrice,
    IsOpen,
    IsPending,
    Qty,
    EntryPrice,
    ExitPrice,
    Pnl,
    PnlPct,
    EntriesToday,
    MinutesSinceEntry,
    InstrumentOf,
    StopPrice,
    TargetPrice,
    OpenLegs,
    TradesToday,
    Mtm,
    TotalPnl,
    RealizedPnl,
    StrategyCapital,
    ConsecutiveLosses,
    NetDelta,
    // Universes
    Top,
    Bottom,
    Held,
    Size,
    Member,
}

/// What a parameter accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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
    Instrument,
    /// A leg name.
    Leg,
    /// A leg or group name.
    LegOrGroup,
    /// A group name.
    Group,
    /// A universe or a ranked part of one.
    Universe,
    /// Any value.
    Any,
}

/// What a function returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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
    Instrument,
    /// The type of the first argument.
    SameAsFirst,
    /// The universe of the argument named `universe`.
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
    Market,
    /// Options and contract facts.
    Options,
    /// Time and the trading calendar.
    Time,
    /// Positions, legs and strategy P&L.
    Positions,
    /// Universes and ranking.
    Universes,
}

/// A built-in function's signature and documentation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FnSpec {
    /// Name as called.
    pub name: &'static str,
    /// Runtime dispatch key.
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
            let text = format!("strategy \"x\"\nlet v = {}\n", f.example);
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
