//! Declarations: products, inputs, vars, types, selectors, universes and timeframes.

use nalgo_charts_time::{DAY_MS, Date};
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
    /// N trades.
    Ticks {
        /// Trades.
        n: u32,
    },
    /// N milliseconds.
    Millis {
        /// Milliseconds.
        n: u32,
    },
    /// N seconds.
    Seconds {
        /// Seconds.
        n: u32,
    },
    /// N minutes.
    Minutes {
        /// Minutes.
        n: u32,
    },
    /// N hours.
    Hours {
        /// Hours.
        n: u32,
    },
    /// The sessions of N dates, counted from 1970-01-01.
    Days {
        /// Days.
        n: u32,
    },
    /// The sessions of N weeks from Monday, counted from the week of 1970-01-01.
    Weeks {
        /// Weeks.
        n: u32,
    },
    /// The sessions of N calendar months, counted from a January.
    Months {
        /// Months.
        n: u32,
    },
    /// The sessions of N calendar years, counted from the year 0.
    Years {
        /// Years.
        n: u32,
    },
}

/// The longest bar, a hundred years.
const LONGEST_MS: i64 = 100 * 366 * DAY_MS;

impl Timeframe {
    /// How a timeframe is written, for messages.
    pub const WRITTEN: &'static str = "a whole number of ms, s, m, h, d, w, mo or y up to a hundred years, such as 250ms, 5m, 4h, 1d or 1mo, or tick or a number of trades such as 100t";

    /// Every trade.
    pub const TICK: Self = Self::Ticks { n: 1 };

    /// One session.
    pub const DAY: Self = Self::Days { n: 1 };

    /// Length in milliseconds of a bar that does not follow the calendar; `None` for ticks, days
    /// and longer units.
    pub const fn fixed_ms(self) -> Option<i64> {
        match self {
            Self::Millis { .. }
            | Self::Seconds { .. }
            | Self::Minutes { .. }
            | Self::Hours { .. } => Some(self.rank()),
            _ => None,
        }
    }

    /// Length in milliseconds of a fixed bar shorter than a day, which counts from its session's
    /// open; a longer one counts from 1970-01-01 in UTC.
    pub const fn intraday_ms(self) -> Option<i64> {
        match self.fixed_ms() {
            Some(ms) if ms < DAY_MS => Some(ms),
            _ => None,
        }
    }

    /// Whether a bar is a number of trades.
    pub const fn is_ticks(self) -> bool {
        matches!(self, Self::Ticks { .. })
    }

    /// Whether its number is one the language takes.
    pub const fn is_valid(self) -> bool {
        match self {
            Self::Ticks { n } => n > 0,
            _ => 0 < self.rank() && self.rank() <= LONGEST_MS,
        }
    }

    /// Reads a timeframe as a series is written: `tick`, `100t`, `250ms`, `30s`, `5m`, `4h`, `1d`,
    /// `1w`, `3mo` or `1y`.
    pub fn from_text(text: &str) -> Option<Self> {
        if text == "tick" {
            return Some(Self::TICK);
        }
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let n: u32 = text.get(..digits)?.parse().ok()?;
        let timeframe = match text.get(digits..)? {
            "t" => Self::Ticks { n },
            "ms" => Self::Millis { n },
            "s" => Self::Seconds { n },
            "m" => Self::Minutes { n },
            "h" => Self::Hours { n },
            "d" => Self::Days { n },
            "w" => Self::Weeks { n },
            "mo" => Self::Months { n },
            "y" => Self::Years { n },
            _ => return None,
        };
        timeframe.is_valid().then_some(timeframe)
    }

    /// Whether whole bars of this timeframe fill every bar of a longer one.
    pub const fn divides(self, longer: Self) -> bool {
        if let (Some(a), Some(b)) = (self.fixed_ms(), longer.fixed_ms()) {
            return b % a == 0;
        }
        if let (Some(a), Some(b)) = (self.months(), longer.months()) {
            return b.is_multiple_of(a);
        }
        match (self, longer) {
            (Self::Ticks { n: a }, Self::Ticks { n: b })
            | (Self::Days { n: a }, Self::Days { n: b })
            | (Self::Weeks { n: a }, Self::Weeks { n: b }) => b.is_multiple_of(a),
            (_, Self::Ticks { .. }) => false,
            // Weeks straddle months and several days straddle both
            (Self::Ticks { .. }, _) | (Self::Days { n: 1 }, _) => {
                longer.fixed_ms().is_none() || self.is_ticks()
            }
            // A session's last bar is cut at the close, so any bar of up to a day fits
            _ => matches!(self.fixed_ms(), Some(ms) if ms <= DAY_MS),
        }
    }

    const fn months(self) -> Option<u64> {
        match self {
            Self::Months { n } => Some(n as u64),
            Self::Years { n } => Some(n as u64 * 12),
            _ => None,
        }
    }

    /// Which bar of this timeframe a date falls in; `None` for one that does not follow the
    /// calendar.
    pub fn bucket_of(self, date: Date) -> Option<i64> {
        // 1970-01-01 lies in the week of the Monday three days before it
        let week = (date.week() + 3).div_euclid(7);
        let month = date.year() * 12 + i32::from(date.month()) - 1;
        let (count, n) = match self {
            Self::Days { n } => (date.epoch_days(), n),
            Self::Weeks { n } => (week, n),
            Self::Months { n } => (month, n),
            Self::Years { n } => (date.year(), n),
            _ => return None,
        };
        Some(i64::from(count).div_euclid(i64::from(n.max(1))))
    }

    /// A rank where a smaller value is a faster series: the length in milliseconds, 0 for ticks.
    pub const fn rank(self) -> i64 {
        let (n, unit) = match self {
            Self::Ticks { .. } => return 0,
            Self::Millis { n } => (n, 1),
            Self::Seconds { n } => (n, 1_000),
            Self::Minutes { n } => (n, 60_000),
            Self::Hours { n } => (n, 3_600_000),
            Self::Days { n } => (n, DAY_MS),
            Self::Weeks { n } => (n, 7 * DAY_MS),
            Self::Months { n } => (n, 31 * DAY_MS),
            Self::Years { n } => (n, 366 * DAY_MS),
        };
        (n as i64).saturating_mul(unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tf(text: &str) -> Timeframe {
        Timeframe::from_text(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn timeframes_run_from_a_millisecond_to_years() {
        for text in [
            "tick", "100t", "1ms", "250ms", "1s", "90s", "7m", "1440m", "4h", "12h", "36h", "3d",
            "2w", "3mo", "12mo", "1y", "100y",
        ] {
            assert_eq!(crate::printer::timeframe_text(tf(text)), text);
        }
        assert_eq!(tf("1t"), Timeframe::TICK);
        for bad in [
            "0m",
            "0t",
            "101y",
            "4294967295y",
            "5",
            "m",
            "5q",
            "-1m",
            "1.5h",
            "5M",
        ] {
            assert_eq!(Timeframe::from_text(bad), None, "{bad}");
        }
        let mut sorted = ["1y", "1mo", "2w", "1s", "1d", "1ms", "4h", "tick", "3d"].map(tf);
        sorted.sort_by_key(|t| t.rank());
        let order = ["tick", "1ms", "1s", "4h", "1d", "3d", "2w", "1mo", "1y"].map(tf);
        assert_eq!(sorted, order);
    }

    #[test]
    fn a_longer_bar_is_made_of_whole_shorter_ones() {
        for (a, b) in [
            ("1ms", "1s"),
            ("30s", "1m"),
            ("5m", "1h"),
            ("7m", "1d"),
            ("1d", "1mo"),
            ("1d", "1y"),
            ("2w", "4w"),
            ("3mo", "1y"),
            ("1y", "24mo"),
            ("12h", "36h"),
            ("24h", "1d"),
            ("tick", "100t"),
            ("10t", "100t"),
            ("100t", "1m"),
            ("tick", "1d"),
        ] {
            assert!(tf(a).divides(tf(b)), "{a} {b}");
        }
        for (a, b) in [
            ("45s", "1m"),
            ("7m", "1h"),
            ("1w", "1mo"),
            ("2d", "1w"),
            ("1d", "1h"),
            ("5mo", "1y"),
            ("36h", "3d"),
            ("1d", "48h"),
            ("30t", "100t"),
            ("1m", "100t"),
            ("1ms", "tick"),
        ] {
            assert!(!tf(a).divides(tf(b)), "{a} {b}");
        }
    }

    #[test]
    fn dates_of_one_bar_share_a_bucket() {
        let date = |text: &str| text.parse::<Date>().unwrap();
        let same = |t: &str, a: &str, b: &str| tf(t).bucket_of(date(a)) == tf(t).bucket_of(date(b));
        assert!(same("1w", "2026-10-12", "2026-10-18"));
        assert!(!same("1w", "2026-10-18", "2026-10-19"));
        assert!(same("3mo", "2026-10-01", "2026-12-31"));
        assert!(!same("3mo", "2026-09-30", "2026-10-01"));
        assert!(same("12mo", "2026-01-01", "2026-12-31"));
        assert!(same("1y", "2026-01-01", "2026-12-31"));
        assert!(!same("1y", "2026-12-31", "2027-01-01"));
        assert!(!same("1d", "2026-10-12", "2026-10-13"));
        assert_eq!(tf("4h").bucket_of(date("2026-10-12")), None);
    }
}
