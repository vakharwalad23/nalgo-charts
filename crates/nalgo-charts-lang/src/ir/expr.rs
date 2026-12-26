//! Expressions, call arguments and stateful nodes.

use super::{BarField, BinOp, UnOp, Value};
#[cfg(feature = "strategy")]
use super::{GroupRef, LegRef, Pick};
use crate::catalog::Func;
use crate::diag::Span;

/// An argument of a function call.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Arg {
    /// A value.
    Value(Ex),
    /// A leg.
    #[cfg(feature = "strategy")]
    Leg(LegRef),
    /// A group.
    #[cfg(feature = "strategy")]
    Group(GroupRef),
    /// A universe index.
    #[cfg(feature = "strategy")]
    Universe(usize),
    /// Left out (an optional parameter without a default).
    Absent,
}

/// A compiled expression.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Ex {
    /// A constant.
    Const(Value),
    /// A var; a per-member var reads the current member of its universe.
    Var(usize),
    /// A per-member var of the member this instrument expression names.
    #[cfg(feature = "strategy")]
    VarOf(usize, Box<Ex>),
    /// A field of a series bar `back` bars ago (0 is the last closed bar).
    Field {
        /// Series index.
        series: usize,
        /// Field.
        field: BarField,
        /// Bars ago.
        back: usize,
    },
    /// A field of a series bar a computed number of bars ago, inside a counted loop.
    FieldAt {
        /// Series index.
        series: usize,
        /// Field.
        field: BarField,
        /// Bars ago; `na` when negative, fractional or beyond the bars kept.
        back: Box<Ex>,
    },
    /// An output of a node.
    Node {
        /// Node index.
        node: usize,
        /// Output index.
        output: usize,
    },
    /// A pure built-in call.
    Call {
        /// Function.
        func: Func,
        /// Arguments in parameter order.
        args: Vec<Arg>,
    },
    /// Unary operator.
    Unary(UnOp, Box<Ex>),
    /// Binary operator.
    Binary(BinOp, Box<Ex>, Box<Ex>),
    /// Conditional value.
    If(Box<Ex>, Box<Ex>, Box<Ex>),
    /// An instrument or selector by index.
    #[cfg(feature = "strategy")]
    Instrument(usize),
    /// A loop variable by slot.
    Loop(usize),
    /// A ranked or filtered set of members.
    #[cfg(feature = "strategy")]
    Members {
        /// Universe index.
        universe: usize,
        /// Which members.
        pick: Pick,
    },
}

/// Kinds of stateful nodes; lengths are fixed for the run.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeKind {
    /// A built-in indicator or series operation.
    Func {
        /// Function.
        func: Func,
        /// Length and constant parameters in parameter order.
        consts: Vec<f64>,
        /// Choice parameters in order.
        choices: Vec<String>,
    },
    /// The value of its input `n` updates ago.
    History(usize),
}

/// A stateful call site.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub struct NodeDef {
    /// What it computes.
    pub kind: NodeKind,
    /// Value inputs, evaluated at each update.
    pub inputs: Vec<Ex>,
    /// Series whose bars it reads directly (indicators of a whole bar).
    pub bars: Option<usize>,
    /// Series whose bar close updates it.
    pub triggers: Vec<usize>,
    /// The universe it is kept per member of.
    #[cfg(feature = "strategy")]
    pub universe: Option<usize>,
    /// Number of outputs.
    pub outputs: usize,
    /// Updates until it is not `na`, plus settling for recursive smoothers.
    pub warmup: usize,
    /// Where it is called, for messages.
    pub span: Span,
}
