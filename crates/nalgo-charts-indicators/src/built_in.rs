//! The built-in indicators as texts of the indicator language: complete, checked by the tests, and
//! ready to run or to start from.

/// One built-in indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    /// Stable id, such as `ema-ribbon`.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// One sentence on what it draws.
    pub description: &'static str,
    /// The indicator text.
    pub text: &'static str,
}

/// The built-in indicator with an id.
pub fn built_in(id: &str) -> Option<&'static BuiltIn> {
    BUILT_INS.iter().find(|b| b.id == id)
}

/// Every built-in indicator, in display order.
pub const BUILT_INS: &[BuiltIn] = &[
    BuiltIn {
        id: "moving-averages",
        name: "Moving averages",
        description: "Four simple moving averages of closes over the price.",
        text: include_str!("../indicators/moving-averages.nsl"),
    },
    BuiltIn {
        id: "ema-ribbon",
        name: "EMA ribbon",
        description: "Fast, middle and slow exponential averages with the space between fast and slow shaded by trend.",
        text: include_str!("../indicators/ema-ribbon.nsl"),
    },
    BuiltIn {
        id: "bull-bear-index",
        name: "Bull and bear index",
        description: "The average of four simple moving averages of different lengths.",
        text: include_str!("../indicators/bull-bear-index.nsl"),
    },
    BuiltIn {
        id: "bollinger-bands",
        name: "Bollinger bands",
        description: "A 20 bar average of closes with bands two standard deviations away and the \
                      space between them shaded.",
        text: include_str!("../indicators/bollinger-bands.nsl"),
    },
    BuiltIn {
        id: "vwap",
        name: "VWAP",
        description: "Volume weighted average price since the session open.",
        text: include_str!("../indicators/vwap.nsl"),
    },
    BuiltIn {
        id: "vwap-bands",
        name: "VWAP bands",
        description: "VWAP with bands a multiple of the deviation of price from it.",
        text: include_str!("../indicators/vwap-bands.nsl"),
    },
    BuiltIn {
        id: "supertrend",
        name: "SuperTrend",
        description: "SuperTrend line colored by direction with markers where the trend turns.",
        text: include_str!("../indicators/supertrend.nsl"),
    },
    BuiltIn {
        id: "parabolic-sar",
        name: "Parabolic SAR",
        description: "Parabolic SAR dots colored by the side of the price they sit on.",
        text: include_str!("../indicators/parabolic-sar.nsl"),
    },
    BuiltIn {
        id: "central-pivot-range",
        name: "Central pivot range",
        description: "Pivot, top and bottom central levels from the previous session.",
        text: include_str!("../indicators/central-pivot-range.nsl"),
    },
    BuiltIn {
        id: "pivot-points",
        name: "Pivot points",
        description: "Pivot points and three levels each side from the previous session, by method.",
        text: include_str!("../indicators/pivot-points.nsl"),
    },
    BuiltIn {
        id: "volume",
        name: "Volume",
        description: "Volume columns colored by the bar's direction with two averages.",
        text: include_str!("../indicators/volume.nsl"),
    },
    BuiltIn {
        id: "macd",
        name: "MACD",
        description: "MACD line, signal and a histogram colored by its sign.",
        text: include_str!("../indicators/macd.nsl"),
    },
    BuiltIn {
        id: "rsi-levels",
        name: "RSI with levels",
        description: "RSI 14 in its own pane with the 70 and 30 levels, the band between them \
                      shaded and markers where it crosses back inside.",
        text: include_str!("../indicators/rsi-levels.nsl"),
    },
    BuiltIn {
        id: "kdj",
        name: "KDJ",
        description: "Stochastic K and D with the J line and the 80 and 20 levels.",
        text: include_str!("../indicators/kdj.nsl"),
    },
    BuiltIn {
        id: "cci",
        name: "CCI",
        description: "Commodity channel index with the 100 and -100 levels.",
        text: include_str!("../indicators/cci.nsl"),
    },
    BuiltIn {
        id: "dmi",
        name: "DMI and ADX",
        description: "+DI, -DI and ADX with the trend level at 25.",
        text: include_str!("../indicators/dmi.nsl"),
    },
    BuiltIn {
        id: "williams-r",
        name: "Williams %R",
        description: "Williams %R with the -20 and -80 levels.",
        text: include_str!("../indicators/williams-r.nsl"),
    },
    BuiltIn {
        id: "momentum",
        name: "Momentum",
        description: "Momentum of the close with a signal line.",
        text: include_str!("../indicators/momentum.nsl"),
    },
    BuiltIn {
        id: "rate-of-change",
        name: "Rate of change",
        description: "Rate of change of the close in percent with a signal line.",
        text: include_str!("../indicators/rate-of-change.nsl"),
    },
    BuiltIn {
        id: "trix",
        name: "TRIX",
        description: "The rate of change of a triple smoothed average with a signal line.",
        text: include_str!("../indicators/trix.nsl"),
    },
    BuiltIn {
        id: "bias",
        name: "Bias",
        description: "How far the close sits from three moving averages, in percent.",
        text: include_str!("../indicators/bias.nsl"),
    },
    BuiltIn {
        id: "brar",
        name: "BRAR",
        description: "The AR and BR sentiment ratios of buying against selling pressure.",
        text: include_str!("../indicators/brar.nsl"),
    },
    BuiltIn {
        id: "energy-cr",
        name: "Energy CR",
        description: "The CR energy ratio against the previous bar's midpoint with a signal line.",
        text: include_str!("../indicators/energy-cr.nsl"),
    },
    BuiltIn {
        id: "psychological-line",
        name: "Psychological line",
        description: "The share of rising closes over the last bars with a signal line.",
        text: include_str!("../indicators/psychological-line.nsl"),
    },
    BuiltIn {
        id: "moving-average-difference",
        name: "Moving average difference",
        description: "The difference of a fast and a slow average with its own average.",
        text: include_str!("../indicators/moving-average-difference.nsl"),
    },
    BuiltIn {
        id: "awesome-oscillator",
        name: "Awesome oscillator",
        description: "The difference of a fast and a slow average of the midpoint as colored columns.",
        text: include_str!("../indicators/awesome-oscillator.nsl"),
    },
    BuiltIn {
        id: "on-balance-volume",
        name: "On balance volume",
        description: "On balance volume with a signal line.",
        text: include_str!("../indicators/on-balance-volume.nsl"),
    },
    BuiltIn {
        id: "volume-ratio",
        name: "Volume ratio",
        description: "Volume on rising bars against volume on falling bars with a signal line.",
        text: include_str!("../indicators/volume-ratio.nsl"),
    },
    BuiltIn {
        id: "price-volume-trend",
        name: "Price volume trend",
        description: "Running sum of volume weighted by the percent change of the close.",
        text: include_str!("../indicators/price-volume-trend.nsl"),
    },
    BuiltIn {
        id: "ease-of-movement",
        name: "Ease of movement",
        description: "How far price moves for the volume traded, averaged.",
        text: include_str!("../indicators/ease-of-movement.nsl"),
    },
    BuiltIn {
        id: "volatility-squeeze",
        name: "Volatility squeeze",
        description: "How far closes drift from their average, with the bars shaded where the Bollinger bands are narrower than the Keltner channel.",
        text: include_str!("../indicators/volatility-squeeze.nsl"),
    },
];
