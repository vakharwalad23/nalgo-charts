//! The checked, compiled program a runner executes. Names are resolved to indices, types and
//! units are checked, constants are folded, and every stateful call site is a node.

mod chart;
mod decls;
mod expr;
#[cfg(feature = "strategy")]
mod market;
#[cfg(feature = "strategy")]
mod orders;
mod rules;
mod values;

pub use chart::{
    BackgroundIr, ChartIr, EdgeIr, FillIr, HlineIr, InputSpec, MarkerAtIr, MarkerIr, PlotIr,
};
pub use decls::{InputDef, SeriesDef, VarDef};
pub use expr::{Arg, Ex, NodeDef, NodeKind};
#[cfg(feature = "strategy")]
pub use market::{
    GroupDef, GroupRef, InstrumentDef, InstrumentKind, LegDef, LegRef, MemberSel, Pick,
    SeriesSource, StrikeIr, UniverseDef, UniverseSourceIr,
};
#[cfg(feature = "strategy")]
pub use orders::{
    ChangeIr, ExitTargetIr, LegSel, NotifyPart, OrderIr, RiskIr, ScheduleIr, SpecIr, TrailIr,
};
pub use rules::{EventIr, RuleIr, St};
pub use values::{BarField, BinOp, Ty, UnOp, Value};

#[cfg(feature = "strategy")]
use crate::tree::Product;

/// A checked script ready to run, with its inputs fixed.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "strategy"), non_exhaustive)]
pub struct Program {
    /// Name.
    pub name: String,
    /// Capital, when given.
    #[cfg(feature = "strategy")]
    pub capital: Option<f64>,
    /// Default product.
    #[cfg(feature = "strategy")]
    pub product: Product,
    /// Inputs and the values in force.
    pub inputs: Vec<InputDef>,
    /// Instruments and selectors.
    #[cfg(feature = "strategy")]
    pub instruments: Vec<InstrumentDef>,
    /// Universes.
    #[cfg(feature = "strategy")]
    pub universes: Vec<UniverseDef>,
    /// Series.
    pub series: Vec<SeriesDef>,
    /// Stateful nodes in update order.
    pub nodes: Vec<NodeDef>,
    /// Vars.
    pub vars: Vec<VarDef>,
    /// Legs.
    #[cfg(feature = "strategy")]
    pub legs: Vec<LegDef>,
    /// Groups.
    #[cfg(feature = "strategy")]
    pub groups: Vec<GroupDef>,
    /// Rules in written order.
    pub rules: Vec<RuleIr>,
    /// Schedule.
    #[cfg(feature = "strategy")]
    pub schedule: ScheduleIr,
    /// Risk.
    #[cfg(feature = "strategy")]
    pub risk: RiskIr,
    /// Loop slots used.
    pub loop_slots: usize,
    /// The instrument whose market sets the session for time events.
    #[cfg(feature = "strategy")]
    pub primary: Option<usize>,
    /// Most orders one evaluation may send.
    #[cfg(feature = "strategy")]
    pub max_orders: usize,
    /// What an indicator draws; `None` for a strategy.
    pub chart: Option<ChartIr>,
}
