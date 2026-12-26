//! Expressions, operators and their precedence.

use serde::{Deserialize, Serialize};

use super::{Duration, Weekday};
use crate::diag::Span;

/// An expression with where it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    /// What it is.
    #[serde(flatten)]
    pub kind: ExprKind,
    /// Where it is.
    #[serde(skip)]
    pub span: Span,
}

impl Expr {
    /// An expression without a position, for trees built in code.
    pub fn new(kind: ExprKind) -> Self {
        Self {
            kind,
            span: Span::default(),
        }
    }
}

/// What an expression is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "expr", rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum ExprKind {
    /// A number.
    Number {
        /// Value.
        value: f64,
    },
    /// A percent as written (`2` for `2%`).
    Percent {
        /// Value as written.
        value: f64,
    },
    /// `true` or `false`.
    Bool {
        /// Value.
        value: bool,
    },
    /// `na`.
    Na,
    /// A string.
    Text {
        /// Value.
        value: String,
    },
    /// A time of day in seconds after midnight.
    Time {
        /// Seconds.
        seconds: u32,
    },
    /// A duration.
    Duration {
        /// Duration.
        duration: Duration,
    },
    /// A date.
    Date {
        /// `YYYY-MM-DD`.
        date: String,
    },
    /// A weekday constant.
    Weekday {
        /// Day.
        day: Weekday,
    },
    /// A color `#rrggbb`, lowercase.
    Color {
        /// `#rrggbb`.
        value: String,
    },
    /// A name.
    Name {
        /// Name.
        name: String,
    },
    /// `target.field`.
    Field {
        /// What the field is read from.
        target: Box<Expr>,
        /// Field name.
        field: String,
    },
    /// `target[offset]`.
    Index {
        /// Series expression, or a per-member leg.
        target: Box<Expr>,
        /// Bars ago, or the member.
        offset: Box<Expr>,
    },
    /// A function call.
    Call {
        /// Function name.
        name: String,
        /// Positional arguments.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<Expr>,
        /// Named arguments in order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        named: Vec<NamedArg>,
    },
    /// `target.name(args)`: reads a plot or marker of a used indicator.
    #[cfg(feature = "strategy")]
    Method {
        /// What it is called on.
        target: Box<Expr>,
        /// Method name.
        name: String,
        /// Positional arguments.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<Expr>,
    },
    /// A unary operator.
    Unary {
        /// Operator.
        op: UnaryOp,
        /// Operand.
        operand: Box<Expr>,
    },
    /// A binary operator.
    Binary {
        /// Operator.
        op: BinaryOp,
        /// Left side.
        left: Box<Expr>,
        /// Right side.
        right: Box<Expr>,
    },
    /// `if c then a else b`.
    If {
        /// Condition.
        condition: Box<Expr>,
        /// Value when true.
        then: Box<Expr>,
        /// Value otherwise.
        otherwise: Box<Expr>,
    },
}

/// A named call argument.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedArg {
    /// Name.
    pub name: String,
    /// Value.
    pub value: Expr,
}

/// A unary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaryOp {
    /// `-x`.
    Neg,
    /// `not x`.
    Not,
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum BinaryOp {
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `*`.
    Mul,
    /// `/`.
    Div,
    /// `==`.
    Eq,
    /// `!=`.
    Ne,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
    /// `and`.
    And,
    /// `or`.
    Or,
    /// `??`.
    Coalesce,
    /// `in`.
    #[cfg(feature = "strategy")]
    In,
}

impl BinaryOp {
    /// Operator as written.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "and",
            Self::Or => "or",
            Self::Coalesce => "??",
            #[cfg(feature = "strategy")]
            Self::In => "in",
        }
    }

    /// Binding strength; higher binds tighter.
    pub const fn precedence(self) -> u8 {
        match self {
            Self::Coalesce => 1,
            Self::Or => 2,
            Self::And => 3,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge => 5,
            #[cfg(feature = "strategy")]
            Self::In => 5,
            Self::Add | Self::Sub => 6,
            Self::Mul | Self::Div => 7,
        }
    }

    /// Whether this is a comparison (which does not chain).
    pub const fn is_comparison(self) -> bool {
        self.precedence() == 5
    }
}

/// Precedence of `not`, between `and` and comparisons.
pub const NOT_PRECEDENCE: u8 = 4;
/// Precedence of unary minus, above `*`.
pub const NEG_PRECEDENCE: u8 = 8;
