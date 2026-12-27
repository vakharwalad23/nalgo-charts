//! Rules, the events that start them, exit reasons and statements.

use serde::{Deserialize, Serialize};

use super::{Change, Duration, ExitSpec, ExitTarget, Expr, Order, Quantity, Trail};
use crate::diag::Span;

/// A rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// What starts it.
    pub event: Event,
    /// Guard checked before the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// Statements.
    pub body: Vec<Stmt>,
    /// Where the `on` line is.
    #[serde(skip)]
    pub span: Span,
}

/// What starts a rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// A bar of a series closed.
    Bar {
        /// Series name.
        series: String,
    },
    /// A trade of an instrument or selector.
    Tick {
        /// Instrument or selector name.
        instrument: String,
    },
    /// Once per trading day at a time.
    Time {
        /// Time of day.
        at: Expr,
        /// How late it may still fire after a late start.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grace: Option<Duration>,
    },
    /// Every interval from the session open.
    Every {
        /// Interval.
        every: Duration,
    },
    /// Once when a run starts.
    Start,
    /// At each session open.
    DayStart,
    /// At each session close.
    DayEnd,
    /// An entry of a leg filled.
    Fill {
        /// Leg, group or `any`.
        leg: String,
    },
    /// A leg closed.
    Exit {
        /// Leg, group or `any`.
        leg: String,
        /// Only for this reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<ExitReason>,
    },
    /// An entry of a leg was rejected.
    Reject {
        /// Leg, group or `any`.
        leg: String,
    },
    /// An entry of a leg was cancelled.
    Cancel {
        /// Leg, group or `any`.
        leg: String,
    },
    /// A risk limit was reached.
    Breach,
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

/// A statement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stmt {
    /// A comment line.
    Comment {
        /// Text.
        text: String,
    },
    /// `buy` or `sell`.
    Order(Box<Order>),
    /// `exit target [price] [qty]`.
    Exit {
        /// What to close.
        target: ExitTarget,
        /// Limit price; market when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<Expr>,
        /// Part to close; all when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        qty: Option<Quantity>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `cancel leg`.
    Cancel {
        /// Leg.
        leg: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `modify leg ...`.
    Modify {
        /// Leg.
        leg: Expr,
        /// Changes in order.
        changes: Vec<Change>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `protect group ...`.
    Protect {
        /// Group.
        group: Expr,
        /// Combined stop.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stop_loss: Option<Box<ExitSpec>>,
        /// Combined target.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<Box<ExitSpec>>,
        /// Combined trailing stop.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trail: Option<Box<Trail>>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `resolve selector`.
    Resolve {
        /// Selector name.
        selector: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `set var = expr`.
    Set {
        /// Var name.
        var: String,
        /// New value.
        value: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `notify "text"`.
    Notify {
        /// Message with `{expr}` placeholders.
        text: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `stop_entries`.
    StopEntries {
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `stop_strategy`.
    StopStrategy {
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `if ... then ... elif ... else ... end`.
    If {
        /// Conditions and bodies in order.
        branches: Vec<Branch>,
        /// Body when no condition holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        otherwise: Option<Vec<Stmt>>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `for name in A to B ... end`: a counted loop, both ends included, fixed before the run.
    Count {
        /// Loop variable.
        var: String,
        /// First value.
        from: Expr,
        /// Last value.
        to: Expr,
        /// Body.
        body: Vec<Stmt>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `for name in set ... end`.
    For {
        /// Loop variable.
        var: String,
        /// Universe expression.
        set: Expr,
        /// Body.
        body: Vec<Stmt>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
}

/// A condition and its body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// Condition.
    pub condition: Expr,
    /// Body.
    pub body: Vec<Stmt>,
}
