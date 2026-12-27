//! Program declarations: inputs, series and vars.

use serde::Serialize;

#[cfg(feature = "strategy")]
use super::SeriesSource;
use super::{Ty, Value};
use crate::diag::Span;
use crate::tree::Timeframe;

/// An input with its value for this run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InputDef {
    /// Name.
    pub name: String,
    /// Type name.
    pub ty: &'static str,
    /// Value in force.
    pub value: serde_json::Value,
}

/// A series.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub struct SeriesDef {
    /// Name.
    pub name: String,
    /// Source.
    #[cfg(feature = "strategy")]
    pub source: SeriesSource,
    /// Bar length.
    pub timeframe: Timeframe,
    /// Closed bars kept (the deepest `x[n]` plus one).
    pub keep: usize,
    /// Closed bars to load before the first rule runs.
    pub warmup: usize,
    /// Where it is declared.
    pub span: Span,
}

/// A var.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub struct VarDef {
    /// Name.
    pub name: String,
    /// Type.
    pub ty: Ty,
    /// Initial value.
    pub initial: Value,
    /// Reset at each session open.
    pub daily: bool,
    /// Kept per member of this universe.
    #[cfg(feature = "strategy")]
    pub per: Option<usize>,
}
