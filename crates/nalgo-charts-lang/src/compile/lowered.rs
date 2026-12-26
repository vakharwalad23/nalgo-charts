//! A lowered expression with its type and clock, and the scope it is lowered in.

use std::collections::BTreeSet;

use super::Symbol;
use crate::ir::{Ex, Ty, Value};

/// Which series an expression reads, and whether it reads anything without a clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Clock {
    /// Series read.
    pub series: BTreeSet<usize>,
    /// Reads state that changes between bars (positions, quotes, vars, the time).
    pub dynamic: bool,
    /// Universes whose current member it reads.
    #[cfg(feature = "strategy")]
    pub universes: BTreeSet<usize>,
}

impl Clock {
    pub(crate) fn dynamic() -> Self {
        Self {
            dynamic: true,
            ..Self::default()
        }
    }

    pub(crate) fn merge(&mut self, other: &Clock) {
        self.series.extend(other.series.iter().copied());
        #[cfg(feature = "strategy")]
        self.universes.extend(other.universes.iter().copied());
        self.dynamic |= other.dynamic;
    }
}

/// A lowered expression.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lowered {
    pub ex: Ex,
    pub ty: Ty,
    pub clock: Clock,
    /// Field names when the value is a record.
    pub fields: &'static [&'static str],
    /// Bars of its fastest series before it is first available.
    pub ready: usize,
    /// Bars before recursive smoothing has settled.
    pub settle: usize,
}

impl Lowered {
    pub(crate) fn new(ex: Ex, ty: Ty, clock: Clock) -> Self {
        Self {
            ex,
            ty,
            clock,
            fields: &[],
            ready: 0,
            settle: 0,
        }
    }

    pub(crate) fn constant(value: Value, ty: Ty) -> Self {
        Self::new(Ex::Const(value), ty, Clock::default())
    }

    /// The placeholder after an error: fits anywhere, so one mistake is reported once.
    pub(crate) fn any() -> Self {
        Self::constant(Value::Na, Ty::Any)
    }

    pub(crate) fn value(&self) -> Option<&Value> {
        match &self.ex {
            Ex::Const(v) => Some(v),
            _ => None,
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.ty == Ty::Number && matches!(self.ex, Ex::Const(Value::Num(n)) if n == 0.0)
    }

    pub(crate) fn with_history(mut self, other: &Lowered) -> Self {
        self.ready = self.ready.max(other.ready);
        self.settle = self.settle.max(other.settle);
        self
    }
}

/// What a local name stands for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Binding {
    /// A function parameter bound to a value.
    Value(Lowered),
    /// A function parameter bound to a named thing, such as a series.
    Alias(Symbol),
    /// A loop variable over the members of a universe.
    #[cfg(feature = "strategy")]
    Loop { slot: usize, universe: usize },
    /// The number of a counted loop.
    Counter { slot: usize },
}

/// Names visible where an expression is lowered.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Scope {
    /// Local names, innermost last.
    pub locals: Vec<(String, Binding)>,
    /// Universes with a current member (loops, rankings, member events).
    #[cfg(feature = "strategy")]
    pub bound: Vec<usize>,
    /// The universe whose member started the rule, for `member()`.
    #[cfg(feature = "strategy")]
    pub member: Option<usize>,
}

impl Scope {
    /// The scope of a rule started by a member of a universe.
    #[cfg(feature = "strategy")]
    pub(crate) fn of_member(universe: Option<usize>) -> Self {
        Self {
            locals: Vec::new(),
            bound: universe.into_iter().collect(),
            member: universe,
        }
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<&Binding> {
        self.locals
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b)
    }

    #[cfg(feature = "strategy")]
    pub(crate) fn binds(&self, universe: usize) -> bool {
        self.bound.contains(&universe)
    }

    #[cfg(feature = "strategy")]
    pub(crate) fn with_member(&self, universe: usize) -> Scope {
        let mut scope = self.clone();
        scope.bound.push(universe);
        scope
    }

    /// The same members without local names, for a `let`, which sees only top-level names.
    pub(crate) fn top_level(&self) -> Scope {
        Scope {
            locals: Vec::new(),
            #[cfg(feature = "strategy")]
            bound: self.bound.clone(),
            #[cfg(feature = "strategy")]
            member: self.member,
        }
    }
}
