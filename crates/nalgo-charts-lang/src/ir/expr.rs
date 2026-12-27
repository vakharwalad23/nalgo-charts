//! Expressions, call arguments and stateful nodes.

use super::{BarField, BinOp, UnOp, Value};
use crate::catalog::Func;
use crate::diag::Span;

/// Which member of a per-member leg, group or var.
#[derive(Clone, Debug, PartialEq)]
pub enum MemberSel {
    /// Not a per-member item, or every member of one where that makes sense (exits, cancels).
    None,
    /// The member of the current loop, ranking or event.
    Current,
    /// The member this instrument expression names.
    Of(Box<Ex>),
}

/// A leg reference.
#[derive(Clone, Debug, PartialEq)]
pub struct LegRef {
    /// Leg index.
    pub leg: usize,
    /// Which member.
    pub member: MemberSel,
}

/// A group reference.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupRef {
    /// Group index.
    pub group: usize,
    /// Which member.
    pub member: MemberSel,
}

/// An argument of a function call.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// A value.
    Value(Ex),
    /// A leg.
    Leg(LegRef),
    /// A group.
    Group(GroupRef),
    /// A universe index.
    Universe(usize),
    /// Left out (an optional parameter without a default).
    Absent,
}

/// A compiled expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Ex {
    /// A constant.
    Const(Value),
    /// A var; a per-member var reads the current member of its universe.
    Var(usize),
    /// A per-member var of the member this instrument expression names.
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
    Instrument(usize),
    /// A loop variable by slot.
    Loop(usize),
    /// A ranked or filtered set of members.
    Members {
        /// Universe index.
        universe: usize,
        /// Which members.
        pick: Pick,
    },
}

/// How a member set is built.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// Every member, in universe order.
    All,
    /// Members held or with an entry working.
    Held,
    /// The `n` highest (`top`) or lowest (`bottom`) by an expression evaluated per member.
    Rank {
        /// How many.
        n: Box<Ex>,
        /// Ranked by.
        by: Box<Ex>,
        /// Highest first when true.
        highest: bool,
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
    pub universe: Option<usize>,
    /// Number of outputs.
    pub outputs: usize,
    /// Updates until it is not `na`, plus settling for recursive smoothers.
    pub warmup: usize,
    /// Where it is called, for messages.
    pub span: Span,
}
