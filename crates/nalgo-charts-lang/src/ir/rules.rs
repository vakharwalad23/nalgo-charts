//! Rules: events and statements.

use super::Ex;
#[cfg(feature = "strategy")]
use super::{
    ChangeIr, ExitTargetIr, GroupRef, LegRef, LegSel, NotifyPart, OrderIr, SpecIr, TrailIr,
};
use crate::diag::Span;
#[cfg(feature = "strategy")]
use crate::tree::{ExitReason, QuantityKind};

/// A compiled event.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum EventIr {
    /// Bar close of a series.
    Bar(usize),
    /// Trade of an instrument or selector.
    #[cfg(feature = "strategy")]
    Tick(usize),
    /// Daily at a time, with a grace in seconds.
    #[cfg(feature = "strategy")]
    Time {
        /// Time of day, fixed for the day (constants, `open()`, `close()`).
        at: Ex,
        /// Seconds late it may still fire.
        grace: i64,
    },
    /// Every so many seconds from the session open.
    #[cfg(feature = "strategy")]
    Every(i64),
    /// Run start.
    #[cfg(feature = "strategy")]
    Start,
    /// Session open.
    #[cfg(feature = "strategy")]
    DayStart,
    /// Session close.
    #[cfg(feature = "strategy")]
    DayEnd,
    /// Entry filled.
    #[cfg(feature = "strategy")]
    Fill(LegSel),
    /// Leg closed.
    #[cfg(feature = "strategy")]
    Exit(LegSel, Option<ExitReason>),
    /// Entry rejected.
    #[cfg(feature = "strategy")]
    Reject(LegSel),
    /// Entry cancelled.
    #[cfg(feature = "strategy")]
    Cancel(LegSel),
    /// Risk limit reached.
    #[cfg(feature = "strategy")]
    Breach,
}

/// A compiled statement.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum St {
    /// Enter or add to a leg.
    #[cfg(feature = "strategy")]
    Order(Box<OrderIr>, Span),
    /// Close.
    #[cfg(feature = "strategy")]
    Exit {
        /// What.
        target: ExitTargetIr,
        /// Limit price.
        limit: Option<Ex>,
        /// Part.
        qty: Option<(QuantityKind, Ex)>,
        /// Where.
        span: Span,
    },
    /// Cancel the working entry.
    #[cfg(feature = "strategy")]
    Cancel(LegRef, Span),
    /// Change exits or the entry price.
    #[cfg(feature = "strategy")]
    Modify(LegRef, Vec<ChangeIr>, Span),
    /// Group exits.
    #[cfg(feature = "strategy")]
    Protect {
        /// Group.
        group: GroupRef,
        /// Stop.
        stop_loss: Option<SpecIr>,
        /// Target.
        target: Option<SpecIr>,
        /// Trail.
        trail: Option<TrailIr>,
        /// Where.
        span: Span,
    },
    /// Resolve a selector.
    #[cfg(feature = "strategy")]
    Resolve(usize, Span),
    /// Set a var.
    Set(usize, Ex, Span),
    /// Message.
    #[cfg(feature = "strategy")]
    Notify(Vec<NotifyPart>, Span),
    /// No more entries today.
    #[cfg(feature = "strategy")]
    StopEntries(Span),
    /// End the run.
    #[cfg(feature = "strategy")]
    StopStrategy(Span),
    /// Branches.
    If(Vec<(Ex, Vec<St>)>, Vec<St>),
    /// A counted loop, both ends included.
    Count {
        /// Loop slot.
        slot: usize,
        /// First value.
        from: i64,
        /// Last value, counting down when below `from`.
        to: i64,
        /// Body.
        body: Vec<St>,
    },
    /// Runs the body once per member.
    #[cfg(feature = "strategy")]
    For {
        /// Loop slot.
        slot: usize,
        /// Universe index.
        universe: usize,
        /// Members.
        set: Ex,
        /// Body.
        body: Vec<St>,
    },
}

/// A compiled rule.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub struct RuleIr {
    /// Event.
    pub event: EventIr,
    /// Guard.
    pub guard: Option<Ex>,
    /// Body.
    pub body: Vec<St>,
    /// The universe whose member the event binds.
    #[cfg(feature = "strategy")]
    pub member_universe: Option<usize>,
    /// Where the rule is.
    pub span: Span,
}
