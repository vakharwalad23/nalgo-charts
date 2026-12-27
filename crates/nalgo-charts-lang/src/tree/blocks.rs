//! The schedule and risk blocks and duration literals.

use serde::{Deserialize, Serialize};

use super::Expr;
use crate::diag::Span;
use crate::lexer::DurationUnit;

/// An entry of the `schedule` block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScheduleEntry {
    /// A comment line.
    Comment {
        /// Text.
        text: String,
    },
    /// `days mon, tue`.
    Days {
        /// Weekdays, Monday is 1.
        days: Vec<Weekday>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `entries from to to`.
    Entries {
        /// First time entries are allowed.
        from: Expr,
        /// Last time entries are allowed.
        to: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `square_off time`.
    SquareOff {
        /// When every leg is closed.
        at: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `skip expiry_day of x` or `only expiry_day of x`.
    ExpiryDay {
        /// Skip expiry days, or trade only on them.
        only: bool,
        /// Underlying or selector name.
        of: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `skip dates d1, d2`.
    SkipDates {
        /// `YYYY-MM-DD` dates.
        dates: Vec<String>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
}

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    /// Monday.
    Mon,
    /// Tuesday.
    Tue,
    /// Wednesday.
    Wed,
    /// Thursday.
    Thu,
    /// Friday.
    Fri,
    /// Saturday.
    Sat,
    /// Sunday.
    Sun,
}

impl Weekday {
    /// Every weekday from Monday.
    pub const ALL: [Self; 7] = [
        Self::Mon,
        Self::Tue,
        Self::Wed,
        Self::Thu,
        Self::Fri,
        Self::Sat,
        Self::Sun,
    ];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Mon => "mon",
            Self::Tue => "tue",
            Self::Wed => "wed",
            Self::Thu => "thu",
            Self::Fri => "fri",
            Self::Sat => "sat",
            Self::Sun => "sun",
        }
    }

    /// Monday is 1, Sunday is 7.
    pub const fn number(self) -> u32 {
        match self {
            Self::Mon => 1,
            Self::Tue => 2,
            Self::Wed => 3,
            Self::Thu => 4,
            Self::Fri => 5,
            Self::Sat => 6,
            Self::Sun => 7,
        }
    }
}

/// An entry of the `risk` block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RiskEntry {
    /// A comment line.
    Comment {
        /// Text.
        text: String,
    },
    /// A single-valued limit: `max_loss_day 5000`.
    Limit {
        /// Which limit.
        limit: RiskLimit,
        /// Rupees, a count, or a percent of capital.
        value: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `cooldown 15m after loss`.
    Cooldown {
        /// How long entries wait after a losing exit.
        wait: Duration,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `lock_profit lock after reach`.
    LockProfit {
        /// Profit kept once `after` is reached.
        lock: Expr,
        /// Profit that arms the lock.
        after: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `trail_profit step per every`.
    TrailProfit {
        /// Raise of the lock.
        step: Expr,
        /// For each further profit of this much.
        per: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `on_breach action`.
    OnBreach {
        /// What happens when a limit is reached.
        action: BreachAction,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
}

/// A single-valued risk limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLimit {
    /// Loss of the day that stops trading.
    MaxLossDay,
    /// Profit of the day that stops trading.
    MaxProfitDay,
    /// Loss since the run started that stops it.
    MaxLossTotal,
    /// Entries per day.
    MaxTradesDay,
    /// Legs open at once.
    MaxOpenLegs,
    /// Losing exits in a row.
    MaxConsecutiveLosses,
}

impl RiskLimit {
    /// Every limit.
    pub const ALL: [Self; 6] = [
        Self::MaxLossDay,
        Self::MaxProfitDay,
        Self::MaxLossTotal,
        Self::MaxTradesDay,
        Self::MaxOpenLegs,
        Self::MaxConsecutiveLosses,
    ];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::MaxLossDay => "max_loss_day",
            Self::MaxProfitDay => "max_profit_day",
            Self::MaxLossTotal => "max_loss_total",
            Self::MaxTradesDay => "max_trades_day",
            Self::MaxOpenLegs => "max_open_legs",
            Self::MaxConsecutiveLosses => "max_consecutive_losses",
        }
    }

    /// Whether the value is money (or a percent of capital) rather than a count.
    pub const fn is_money(self) -> bool {
        matches!(
            self,
            Self::MaxLossDay | Self::MaxProfitDay | Self::MaxLossTotal
        )
    }
}

/// What a breach of a risk limit does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreachAction {
    /// Exit everything and stop entries until the next session.
    StopDay,
    /// Keep positions, stop entries for the day.
    StopEntries,
    /// Exit everything and end the run.
    StopStrategy,
}

impl BreachAction {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::StopDay => "stop_day",
            Self::StopEntries => "stop_entries",
            Self::StopStrategy => "stop_strategy",
        }
    }
}

/// A duration literal as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duration {
    /// Count.
    pub value: u32,
    /// Unit.
    pub unit: DurationUnit,
}

impl Duration {
    /// Length in seconds.
    pub const fn seconds(self) -> i64 {
        self.value as i64 * self.unit.seconds()
    }
}
