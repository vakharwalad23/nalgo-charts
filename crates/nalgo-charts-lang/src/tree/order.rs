//! Orders and their options: side, size, price, exits, targets, trails, changes and exit reasons.

use serde::{Deserialize, Serialize};

use super::{Duration, Expr, Product};
use crate::diag::Span;

/// Side of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Buy.
    Buy,
    /// Sell.
    Sell,
}

impl Side {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }
}

/// `buy` or `sell` with its options.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    /// Side.
    pub side: Side,
    /// Instrument expression.
    pub instrument: Expr,
    /// How much.
    pub size: Size,
    /// How it is priced.
    pub price: Price,
    /// Leg name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leg: Option<String>,
    /// Group name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Exit the group's filled legs when another leg of the same entry is rejected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_or_none: bool,
    /// Product; the strategy default when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<Product>,
    /// Validity; day when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validity: Option<Validity>,
    /// Send only once this leg filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Cancel an unfilled entry after this long.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_after: Option<Duration>,
    /// Stop loss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_loss: Option<ExitSpec>,
    /// Targets, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Target>,
    /// Trailing stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<Trail>,
    /// Time the leg is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_at: Option<Expr>,
    /// Check exits only at this series' bar close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_close: Option<String>,
    /// Free text carried to the order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

/// Order validity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Validity {
    /// Until the end of the day.
    Day,
    /// Immediate or cancel.
    Ioc,
}

/// How much an order is for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    /// How `amount` is read.
    pub kind: SizeKind,
    /// The amount.
    pub amount: Expr,
}

/// How a size amount is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeKind {
    /// Lots.
    Lots,
    /// Units (shares, contracts times lot size).
    Units,
    /// Notional value in money.
    Value,
    /// Percent of strategy capital.
    Capital,
    /// Money at risk (or percent of capital) over the stop distance.
    Risk,
}

/// Price of an order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Price {
    /// At market.
    Market,
    /// At a limit.
    Limit {
        /// Limit price.
        price: Expr,
    },
    /// Released at a trigger, at market or at a limit.
    Stop {
        /// Trigger price.
        trigger: Expr,
        /// Limit price once triggered; market when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<Expr>,
    },
}

/// A part of a position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    /// How `amount` is read: lots, units or a percent of the open quantity.
    pub kind: QuantityKind,
    /// Amount.
    pub amount: Expr,
}

/// How a partial quantity is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityKind {
    /// Lots.
    Lots,
    /// Units.
    Units,
    /// Percent of the open quantity.
    Percent,
}

/// What an `exit` closes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExitTarget {
    /// Every leg.
    All,
    /// A leg, a group or an instrument.
    Named {
        /// The expression naming it.
        target: Expr,
    },
}

/// A stop, target or trail distance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExitSpec {
    /// How `value` is read.
    pub kind: ExitKind,
    /// Distance or price.
    pub value: Expr,
    /// For `at`: re-evaluate and only tighten.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow: bool,
}

/// How an exit value is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitKind {
    /// Price points from the entry.
    Points,
    /// Percent of the entry price (the value is a percent).
    Percent,
    /// Money of profit or loss on the leg; `inr` is its older name.
    #[serde(alias = "inr")]
    Money,
    /// An absolute price.
    At,
}

/// A target with the part it closes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Where.
    pub spec: ExitSpec,
    /// Part of the entry quantity it closes; the rest when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<Expr>,
}

/// A trailing stop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trail {
    /// Distance kept from the best price.
    pub distance: ExitSpec,
    /// Move only in steps of this much.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<ExitSpec>,
    /// Start trailing once the trade is this far in profit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ExitSpec>,
}

/// A change made by `modify`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "set", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    /// New stop loss.
    StopLoss {
        /// Spec.
        spec: ExitSpec,
    },
    /// New single target.
    Target {
        /// Spec.
        spec: ExitSpec,
    },
    /// New trailing stop.
    Trail {
        /// Trail.
        trail: Trail,
    },
    /// New limit price of the working entry.
    Limit {
        /// Price.
        price: Expr,
    },
}

/// Why a leg closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitReason {
    /// Its stop loss.
    Stop,
    /// A target.
    Target,
    /// Its trailing stop.
    Trail,
    /// Its `exit_at` time.
    Time,
    /// An `exit` statement.
    Signal,
    /// The schedule's square-off.
    SquareOff,
    /// A strategy risk limit.
    Risk,
    /// Its group's protection.
    Group,
    /// Closed outside the strategy.
    External,
}

impl ExitReason {
    /// Every reason.
    pub const ALL: [Self; 9] = [
        Self::Stop,
        Self::Target,
        Self::Trail,
        Self::Time,
        Self::Signal,
        Self::SquareOff,
        Self::Risk,
        Self::Group,
        Self::External,
    ];

    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Target => "target",
            Self::Trail => "trail",
            Self::Time => "time",
            Self::Signal => "signal",
            Self::SquareOff => "square_off",
            Self::Risk => "risk",
            Self::Group => "group",
            Self::External => "external",
        }
    }
}
