//! Declarations: products, inputs, vars, types, selectors, universes and timeframes.

use serde::{Deserialize, Serialize};

use super::Expr;
use crate::diag::Span;

/// Order product.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    /// Same day.
    Intraday,
    /// Cash delivery.
    Delivery,
    /// Derivatives carried overnight.
    Carryforward,
    /// Margin trading facility.
    Mtf,
}

impl Product {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Intraday => "intraday",
            Self::Delivery => "delivery",
            Self::Carryforward => "carryforward",
            Self::Mtf => "mtf",
        }
    }

    /// Every product.
    pub const ALL: [Self; 4] = [
        Self::Intraday,
        Self::Delivery,
        Self::Carryforward,
        Self::Mtf,
    ];
}

/// An input the user can change per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Name.
    pub name: String,
    /// Default value (a literal).
    pub default: Expr,
    /// Lowest allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<Expr>,
    /// Highest allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<Expr>,
    /// Step for optimizers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Expr>,
    /// Allowed values of a text input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// State kept between evaluations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Var {
    /// Name.
    pub name: String,
    /// Declared type, needed when the initial value is `na`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<TypeName>,
    /// Initial value.
    pub initial: Expr,
    /// Reset at each session open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daily: bool,
    /// One value per member of this universe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per: Option<String>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// A type name written in a `var`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeName {
    /// Number.
    Number,
    /// Percent.
    Percent,
    /// Bool.
    Bool,
    /// Time of day.
    Time,
    /// Duration.
    Duration,
    /// Date.
    Date,
    /// Text.
    Text,
    /// Instrument.
    Instrument,
}

impl TypeName {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Percent => "percent",
            Self::Bool => "bool",
            Self::Time => "time",
            Self::Duration => "duration",
            Self::Date => "date",
            Self::Text => "text",
            Self::Instrument => "instrument",
        }
    }

    /// Every type name.
    pub const ALL: [Self; 8] = [
        Self::Number,
        Self::Percent,
        Self::Bool,
        Self::Time,
        Self::Duration,
        Self::Date,
        Self::Text,
        Self::Instrument,
    ];
}

/// Which expiry a selector picks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cycle", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expiry {
    /// The nth weekly expiry not yet settled.
    Weekly {
        /// 0 is the nearest.
        n: u32,
    },
    /// The nth monthly expiry not yet settled.
    Monthly {
        /// 0 is the nearest.
        n: u32,
    },
    /// The nth expiry of any cycle.
    Nearest {
        /// 0 is the nearest.
        n: u32,
    },
    /// A fixed date.
    Date {
        /// `YYYY-MM-DD`.
        date: String,
    },
}

/// Which strike an option selector picks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum Strike {
    /// Listed strikes from ATM: `atm`, `atm + 2`, `atm - 1`.
    Atm {
        /// Steps from ATM, positive above.
        offset: Expr,
    },
    /// In the money by n strikes.
    Itm {
        /// Strikes.
        n: Expr,
    },
    /// Out of the money by n strikes.
    Otm {
        /// Strikes.
        n: Expr,
    },
    /// Nearest strike to ATM plus these points.
    Points {
        /// Points, signed.
        value: Expr,
    },
    /// Nearest strike to the reference price moved by this percent.
    Percent {
        /// Percent, signed.
        value: Expr,
    },
    /// Exactly this strike.
    Strike {
        /// Strike price.
        value: Expr,
    },
    /// Nearest absolute delta.
    Delta {
        /// From 0 to 1.
        value: Expr,
    },
    /// Nearest last price, or nearest at or below, or at or above.
    Premium {
        /// Rupees.
        value: Expr,
        /// `below` or `above`; nearest either way when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side: Option<PremiumSide>,
    },
}

/// Side of a premium selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PremiumSide {
    /// At or below the value.
    Below,
    /// At or above the value.
    Above,
}

/// Call or put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Right {
    /// Call.
    Call,
    /// Put.
    Put,
}

/// Where universe members come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum UniverseSource {
    /// Members of an index, by the index key.
    Members {
        /// Index key, such as `INDEX.X`.
        index: String,
    },
    /// A fixed list of instrument keys.
    List {
        /// Keys.
        keys: Vec<String>,
    },
}

/// Bar length of a series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "unit", rename_all = "snake_case", deny_unknown_fields)]
pub enum Timeframe {
    /// Every trade.
    Tick,
    /// N minutes, 1 to 375.
    Minutes {
        /// Minutes.
        n: u32,
    },
    /// N hours, 1 or 2.
    Hours {
        /// Hours.
        n: u32,
    },
    /// One session.
    Day,
    /// One week of sessions.
    Week,
    /// One calendar month of sessions.
    Month,
}

impl Timeframe {
    /// Length in seconds of an intraday bar; `None` for ticks and for day, week and month bars.
    pub const fn intraday_seconds(self) -> Option<i64> {
        match self {
            Self::Minutes { n } => Some(n as i64 * 60),
            Self::Hours { n } => Some(n as i64 * 3_600),
            Self::Tick | Self::Day | Self::Week | Self::Month => None,
        }
    }

    /// Reads `tick`, `1m` to `375m`, `1h`, `2h`, `1d`, `1w` or `1mo`, as a series is written.
    pub fn from_text(text: &str) -> Option<Self> {
        if text == "tick" {
            return Some(Self::Tick);
        }
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let n: u32 = text.get(..digits)?.parse().ok()?;
        match text.get(digits..)? {
            "m" if (1..=375).contains(&n) => Some(Self::Minutes { n }),
            "h" if (1..=2).contains(&n) => Some(Self::Hours { n }),
            "d" if n == 1 => Some(Self::Day),
            "w" if n == 1 => Some(Self::Week),
            "mo" if n == 1 => Some(Self::Month),
            _ => None,
        }
    }

    /// A rank where a smaller value is a faster series.
    pub const fn rank(self) -> i64 {
        match self {
            Self::Tick => 0,
            Self::Minutes { n } => n as i64 * 60,
            Self::Hours { n } => n as i64 * 3_600,
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Month => 31 * 86_400,
        }
    }
}
