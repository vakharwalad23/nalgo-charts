//! The canonical strategy tree. Its JSON form is what is stored; the text form parses to it and
//! prints from it. Spans are kept in memory for diagnostics and never serialized.

mod blocks;
mod chart;
mod decl;
mod expr;
mod order;
mod rule;

pub use blocks::{BreachAction, Duration, RiskEntry, RiskLimit, ScheduleEntry, Weekday};
pub use chart::{
    Background, Fill, Form, Hline, LineStyle, Marker, MarkerAt, MarkerShape, Placement, Plot,
    PlotStyle,
};
pub use decl::{
    Expiry, Input, PremiumSide, Product, Right, Strike, Timeframe, TypeName, UniverseSource, Var,
};
pub use expr::{BinaryOp, Expr, ExprKind, NEG_PRECEDENCE, NOT_PRECEDENCE, NamedArg, UnaryOp};
pub use order::{
    Change, ExitKind, ExitSpec, ExitTarget, Order, Price, Quantity, QuantityKind, Side, Size,
    SizeKind, Target, Trail, Validity,
};
pub use rule::{Branch, Event, ExitReason, Rule, Stmt};

use serde::{Deserialize, Serialize};

use crate::diag::Span;

/// Language version written in every tree.
pub const LANGUAGE: &str = "nalgo-strategy/2";

/// A whole strategy or chart indicator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strategy {
    /// Language version, `nalgo-strategy/2`.
    pub language: String,
    /// Strategy or indicator; a stored tree without it is a strategy.
    #[serde(default, skip_serializing_if = "Form::is_strategy")]
    pub form: Form,
    /// Name from the `strategy` or `indicator` line.
    pub name: String,
    /// Declarations, blocks, rules and comments in the order written.
    pub items: Vec<Item>,
    /// Where the `strategy` line is.
    #[serde(skip)]
    pub span: Span,
}

impl Strategy {
    /// The same strategy working with another capital, as a run that names its own gives it.
    #[must_use]
    pub fn with_capital(mut self, amount: f64) -> Self {
        let own = Expr::new(ExprKind::Number { value: amount });
        for item in &mut self.items {
            if let Item::Capital { value, .. } = item {
                *value = own;
                return self;
            }
        }
        let item = Item::Capital {
            value: own,
            span: Span::default(),
        };
        self.items.insert(0, item);
        self
    }
}

/// A top-level item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    /// A comment line.
    Comment {
        /// Text after `#`.
        text: String,
    },
    /// `description "..."`.
    Description {
        /// Text.
        text: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `capital 500000`.
    Capital {
        /// Rupees.
        value: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `product intraday`.
    Product {
        /// Default product of orders.
        product: Product,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `input name = default ...`.
    Input(Input),
    /// `instrument name = "KEY"`.
    Instrument {
        /// Name.
        name: String,
        /// Platform key, such as `ACME.X`.
        key: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `future name = underlying expiry ...`.
    Future {
        /// Name.
        name: String,
        /// Underlying instrument name.
        underlying: String,
        /// Which expiry.
        expiry: Expiry,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `option name = underlying expiry ... strike ... call|put`.
    Option {
        /// Name.
        name: String,
        /// Underlying instrument name.
        underlying: String,
        /// Which expiry.
        expiry: Expiry,
        /// Which strike.
        strike: Strike,
        /// Call or put.
        right: Right,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `universe name = members "KEY"` or a list of keys.
    Universe {
        /// Name.
        name: String,
        /// Where the members come from.
        source: UniverseSource,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `series name = source every timeframe`.
    Series {
        /// Name.
        name: String,
        /// Instrument, selector or universe name.
        source: String,
        /// Bar length.
        timeframe: Timeframe,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `let name = expr`.
    Let {
        /// Name.
        name: String,
        /// Value.
        value: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `define name(a, b) = expr`.
    Define {
        /// Name.
        name: String,
        /// Parameter names.
        params: Vec<String>,
        /// Body.
        body: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `var name [: type] = initial [daily] [per universe]`.
    Var(Var),
    /// `schedule ... end`.
    Schedule {
        /// Entries in order.
        entries: Vec<ScheduleEntry>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `risk ... end`.
    Risk {
        /// Entries in order.
        entries: Vec<RiskEntry>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `on event [when cond] ... end`.
    Rule(Rule),
    /// `overlay` or `pane`: where an indicator draws.
    Placement {
        /// Where.
        placement: Placement,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `plot ...`.
    Plot(Plot),
    /// `hline ...`.
    Hline(Hline),
    /// `fill ...`.
    Fill(Fill),
    /// `marker ...`.
    Marker(Marker),
    /// `background ...`.
    Background(Background),
    /// `use indicator "NAME" version N as ALIAS`.
    UseIndicator {
        /// The saved indicator's name.
        name: String,
        /// Its version, pinned.
        version: u32,
        /// Name the strategy calls it by.
        alias: String,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
}
