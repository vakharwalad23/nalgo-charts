//! What a strategy trades: instruments, selectors, universes, legs and groups.

use super::Ex;
use crate::diag::Span;
use crate::tree::{Expiry, PremiumSide, Right};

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
