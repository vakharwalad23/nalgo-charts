//! The indicator language: text and tree forms, checks, indicator functions, and the runner that
//! turns a chart's bars into rows of values to draw.

pub mod bars;
pub mod catalog;
pub mod chart;
pub mod compile;
pub mod diag;
mod ids;
pub mod indicators;
pub mod ir;
pub mod lexer;
pub mod ops;
pub mod parser;
pub mod printer;
mod store;
pub mod tree;
#[cfg(feature = "strategy")]
pub mod uses;

#[cfg(feature = "strategy")]
pub use compile::Requirements;
pub use compile::{
    Compiled, Context, InputValues, Limits, check_text, check_text_in, compile, compile_in,
};
pub use diag::{Diagnostic, Diagnostics, Severity, Span};
#[cfg(feature = "strategy")]
pub use ids::InstrumentId;
pub use nalgo_charts_detect as patterns;
pub use parser::{Parsed, parse, parse_expr};
pub use printer::print;
pub use tree::{LANGUAGE, Script};
#[cfg(feature = "strategy")]
pub use uses::{UsedIndicator, check_text_with, compile_with, used_indicators};
