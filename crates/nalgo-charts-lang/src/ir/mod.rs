//! The checked, compiled program the runtime executes. Names are resolved to indices, types and
//! units are checked, constants are folded, and every stateful call site is a node.

mod chart;
mod decls;
mod expr;
mod rules;
mod values;

pub use chart::{
    BackgroundIr, ChartIr, EdgeIr, FillIr, HlineIr, InputSpec, MarkerAtIr, MarkerIr, PlotIr,
};
pub use decls::{
    GroupDef, InputDef, InstrumentDef, InstrumentKind, LegDef, SeriesDef, SeriesSource, StrikeIr,
    UniverseDef, UniverseSourceIr, VarDef,
};
pub use expr::{Arg, Ex, GroupRef, LegRef, MemberSel, NodeDef, NodeKind, Pick};
pub use rules::{
    ChangeIr, EventIr, ExitTargetIr, LegSel, NotifyPart, OrderIr, RiskIr, RuleIr, ScheduleIr,
    SpecIr, St, TrailIr,
};
pub use values::{BarField, BinOp, Ty, UnOp, Value};

use crate::tree::Product;

/// A checked strategy ready to run, with its inputs fixed.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// Name.
    pub name: String,
    /// Capital, when given.
    pub capital: Option<f64>,
    /// Default product.
    pub product: Product,
    /// Inputs and the values in force.
    pub inputs: Vec<InputDef>,
    /// Instruments and selectors.
    pub instruments: Vec<InstrumentDef>,
    /// Universes.
    pub universes: Vec<UniverseDef>,
    /// Series.
    pub series: Vec<SeriesDef>,
    /// Stateful nodes in update order.
    pub nodes: Vec<NodeDef>,
    /// Vars.
    pub vars: Vec<VarDef>,
    /// Legs.
    pub legs: Vec<LegDef>,
    /// Groups.
    pub groups: Vec<GroupDef>,
    /// Rules in written order.
    pub rules: Vec<RuleIr>,
    /// Schedule.
    pub schedule: ScheduleIr,
    /// Risk.
    pub risk: RiskIr,
    /// Loop slots used.
    pub loop_slots: usize,
    /// The instrument whose market sets the session for time events.
    pub primary: Option<usize>,
    /// Most orders one evaluation may send.
    pub max_orders: usize,
    /// What an indicator draws; `None` for a strategy.
    pub chart: Option<ChartIr>,
}
