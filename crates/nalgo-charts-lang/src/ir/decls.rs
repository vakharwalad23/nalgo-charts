//! Program declarations: inputs, instruments, universes, series, vars, legs and groups.

use serde::Serialize;

use super::{Ex, Ty, Value};
use crate::diag::Span;
use crate::tree::{Expiry, PremiumSide, Right, Timeframe};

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

/// What an instrument name stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum InstrumentKind {
    /// A fixed instrument by key.
    Fixed {
        /// Platform key.
        key: String,
    },
    /// A futures selector.
    Future {
        /// Underlying instrument index.
        underlying: usize,
        /// Which expiry.
        expiry: Expiry,
    },
    /// An option selector.
    Option {
        /// Underlying instrument index.
        underlying: usize,
        /// Which expiry.
        expiry: Expiry,
        /// Which strike.
        strike: StrikeIr,
        /// Call or put.
        right: Right,
    },
}

/// A compiled strike selector.
#[derive(Clone, Debug, PartialEq)]
pub enum StrikeIr {
    /// Listed strikes from ATM.
    Atm(Ex),
    /// In the money by n strikes.
    Itm(Ex),
    /// Out of the money by n strikes.
    Otm(Ex),
    /// ATM plus points.
    Points(Ex),
    /// Reference moved by a percent.
    Percent(Ex),
    /// Exact strike.
    Strike(Ex),
    /// Nearest absolute delta.
    Delta(Ex),
    /// Nearest premium, or nearest on one side.
    Premium(Ex, Option<PremiumSide>),
}

/// A named instrument or selector.
#[derive(Clone, Debug, PartialEq)]
pub struct InstrumentDef {
    /// Name.
    pub name: String,
    /// Fixed or selector.
    pub kind: InstrumentKind,
    /// Where it is declared.
    pub span: Span,
}

/// Where universe members come from.
#[derive(Clone, Debug, PartialEq)]
pub enum UniverseSourceIr {
    /// Members of the index with this key.
    Members(String),
    /// These keys.
    List(Vec<String>),
}

/// A universe.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseDef {
    /// Name.
    pub name: String,
    /// Source.
    pub source: UniverseSourceIr,
    /// Where it is declared.
    pub span: Span,
}

/// What a series is built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesSource {
    /// An instrument or selector by index.
    Instrument(usize),
    /// Every member of a universe.
    Universe(usize),
}

/// A series.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesDef {
    /// Name.
    pub name: String,
    /// Source.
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
    pub per: Option<usize>,
}

/// A leg.
#[derive(Clone, Debug, PartialEq)]
pub struct LegDef {
    /// Name; generated names start with `_`.
    pub name: String,
    /// Kept per member of this universe.
    pub per: Option<usize>,
    /// Where it is first named.
    pub span: Span,
}

/// A group.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupDef {
    /// Name.
    pub name: String,
    /// Kept per member of this universe.
    pub per: Option<usize>,
}
