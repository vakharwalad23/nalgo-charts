//! Static types, constant values, bar fields and operators.

#[cfg(feature = "strategy")]
use crate::ids::InstrumentId;
use nalgo_charts_time::Date;
use serde::{Deserialize, Serialize};

/// A static type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Ty {
    /// Number.
    Number,
    /// Percent (a fraction).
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
    #[cfg(feature = "strategy")]
    Instrument,
    /// A color `0xRRGGBB`.
    Color,
    /// A set of members of the universe with this index.
    #[cfg(feature = "strategy")]
    Members(usize),
    /// A node's several outputs, read by field.
    Record,
    /// `na`, or a value whose type is unknown after an error; fits anywhere.
    Any,
}

impl Ty {
    /// Name used in messages.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Number => "a number",
            Self::Percent => "a percent",
            Self::Bool => "a bool",
            Self::Time => "a time",
            Self::Duration => "a duration",
            Self::Date => "a date",
            Self::Text => "a text",
            #[cfg(feature = "strategy")]
            Self::Instrument => "an instrument",
            Self::Color => "a color",
            #[cfg(feature = "strategy")]
            Self::Members(_) => "a set of universe members",
            Self::Record => "several values (pick one with a field)",
            Self::Any => "any value",
        }
    }

    /// Whether it is one value, not a record or a set.
    pub(crate) const fn is_single(self) -> bool {
        match self {
            Self::Record => false,
            #[cfg(feature = "strategy")]
            Self::Members(_) => false,
            _ => true,
        }
    }

    /// Whether a value of type `other` can be used where `self` is expected.
    pub fn accepts(self, other: Ty) -> bool {
        self == other || self == Ty::Any || other == Ty::Any
    }
}

/// A value known at compile time or computed at run time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum Value {
    /// Missing.
    Na,
    /// A number or percent (percents are fractions).
    Num(f64),
    /// A bool.
    Bool(bool),
    /// Seconds after midnight.
    Time(u32),
    /// Seconds.
    Duration(i64),
    /// A date.
    Date(Date),
    /// A text.
    Text(String),
    /// An instrument by its id.
    #[cfg(feature = "strategy")]
    Inst(InstrumentId),
    /// Members of a universe, in order.
    #[cfg(feature = "strategy")]
    Members(Vec<InstrumentId>),
    /// A color `0xRRGGBB`.
    Color(u32),
}

impl Value {
    /// The number, when it is one.
    pub fn num(&self) -> Option<f64> {
        match self {
            Self::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }

    /// The bool; `na` and non-bools read as false.
    pub fn truthy(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    /// Whether it is missing.
    pub fn is_na(&self) -> bool {
        match self {
            Self::Na => true,
            Self::Num(n) => !n.is_finite(),
            _ => false,
        }
    }
}

/// A field of a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarField {
    /// Open.
    Open,
    /// High.
    High,
    /// Low.
    Low,
    /// Close.
    Close,
    /// Volume.
    Volume,
    /// Open interest.
    Oi,
    /// (high + low) / 2.
    Hl2,
    /// (high + low + close) / 3.
    Hlc3,
    /// (open + high + low + close) / 4.
    Ohlc4,
    /// Bar open time of day.
    Time,
}

impl BarField {
    /// The field called `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "open" => Self::Open,
            "high" => Self::High,
            "low" => Self::Low,
            "close" => Self::Close,
            "volume" => Self::Volume,
            "oi" => Self::Oi,
            "hl2" => Self::Hl2,
            "hlc3" => Self::Hlc3,
            "ohlc4" => Self::Ohlc4,
            "time" => Self::Time,
            _ => return None,
        })
    }
}

/// Unary operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnOp {
    /// Negation.
    Neg,
    /// Logical not.
    Not,
}

/// Binary operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub enum BinOp {
    /// Addition (numbers, percents, time plus duration).
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Division.
    Div,
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
    /// Less.
    Lt,
    /// Less or equal.
    Le,
    /// Greater.
    Gt,
    /// Greater or equal.
    Ge,
    /// Logical and.
    And,
    /// Logical or.
    Or,
    /// First value unless it is missing.
    Coalesce,
    /// Instrument in a member set.
    #[cfg(feature = "strategy")]
    In,
}
