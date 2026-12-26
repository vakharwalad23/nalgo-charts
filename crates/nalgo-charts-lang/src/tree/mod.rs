//! The canonical tree of a script. Its JSON form is what is stored; the text form parses to it and
//! prints from it. Spans are kept in memory for diagnostics and never serialized.

#[cfg(feature = "strategy")]
mod blocks;
mod chart;
mod decl;
mod expr;
#[cfg(feature = "strategy")]
mod market;
#[cfg(feature = "strategy")]
mod order;
mod rule;
mod time;

#[cfg(feature = "strategy")]
pub use blocks::{BreachAction, RiskEntry, RiskLimit, ScheduleEntry};
pub use chart::{
    Background, Fill, Form, Hline, LineStyle, Marker, MarkerAt, MarkerShape, Placement, Plot,
    PlotStyle,
};
pub use decl::{Input, Timeframe, TypeName, Var};
pub use expr::{BinaryOp, Expr, ExprKind, NEG_PRECEDENCE, NOT_PRECEDENCE, NamedArg, UnaryOp};
#[cfg(feature = "strategy")]
pub use market::{Expiry, PremiumSide, Product, Right, Strike, UniverseSource};
#[cfg(feature = "strategy")]
pub use order::{
    Change, ExitKind, ExitReason, ExitSpec, ExitTarget, Order, Price, Quantity, QuantityKind, Side,
    Size, SizeKind, Target, Trail, Validity,
};
pub use rule::{Branch, Event, Rule, Stmt};
pub use time::{Duration, Weekday};

use serde::{Deserialize, Serialize};

use crate::diag::Span;

/// Language version written in every tree.
// The name is part of stored trees, so it stays
pub const LANGUAGE: &str = "nalgo-strategy/2";

/// A whole script: an indicator, or a strategy with the `strategy` feature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// Language version, `nalgo-strategy/2`.
    pub language: String,
    /// Which form it has; a stored tree without it is a strategy.
    #[cfg_attr(
        feature = "strategy",
        serde(default, skip_serializing_if = "Form::is_strategy")
    )]
    pub form: Form,
    /// Name from the first line.
    pub name: String,
    /// Declarations, blocks, rules and comments in the order written.
    pub items: Vec<Item>,
    /// Where the first line is.
    #[serde(skip)]
    pub span: Span,
}

#[cfg(feature = "strategy")]
impl Script {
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
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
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
    #[cfg(feature = "strategy")]
    Capital {
        /// Money.
        value: Expr,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `product intraday`.
    #[cfg(feature = "strategy")]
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
    #[cfg(feature = "strategy")]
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
    #[cfg(feature = "strategy")]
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
    #[cfg(feature = "strategy")]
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
    #[cfg(feature = "strategy")]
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
        /// `chart`; in a strategy an instrument, selector or universe name.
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
    /// `var name [: type] = initial [daily]`.
    Var(Var),
    /// `schedule ... end`.
    #[cfg(feature = "strategy")]
    Schedule {
        /// Entries in order.
        entries: Vec<ScheduleEntry>,
        /// Where it is.
        #[serde(skip)]
        span: Span,
    },
    /// `risk ... end`.
    #[cfg(feature = "strategy")]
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
    #[cfg(feature = "strategy")]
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
