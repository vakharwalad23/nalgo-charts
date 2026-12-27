//! Closed bars per series and instrument, and indicator state per node and member.

use std::collections::{HashMap, VecDeque};
use std::hash::BuildHasherDefault;

use crate::ids::InstrumentId;

use crate::ids::{ByInstrument, IdHasher};
use crate::indicators::{self, Bar, Indicator};
use crate::ir::{BarField, NodeDef, Value};

/// A closed bar with its open time of day.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StoredBar {
    pub bar: Bar,
    pub time: u32,
}

/// One node's state for one member.
#[derive(Clone, Debug)]
pub(crate) struct NodeState {
    pub indicator: Box<dyn Indicator>,
    pub out: Vec<Value>,
}

// Node state by the member it is of, `None` for a node outside universes
type ByMember = HashMap<Option<InstrumentId>, NodeState, BuildHasherDefault<IdHasher>>;

/// Bars and node state.
#[derive(Clone, Debug, Default)]
pub(crate) struct Store {
    series: Vec<ByInstrument<VecDeque<StoredBar>>>,
    keep: Vec<usize>,
    nodes: Vec<ByMember>,
}

impl Store {
    pub fn new(keep: Vec<usize>, nodes: usize) -> Self {
        Self {
            series: keep.iter().map(|_| ByInstrument::default()).collect(),
            keep: keep.into_iter().map(|k| k.max(1)).collect(),
            nodes: (0..nodes).map(|_| ByMember::default()).collect(),
        }
    }

    pub fn push(&mut self, series: usize, inst: InstrumentId, bar: StoredBar) {
        let keep = self.keep.get(series).copied().unwrap_or(1);
        if let Some(map) = self.series.get_mut(series) {
            let bars = map.entry(inst).or_default();
            bars.push_back(bar);
            while bars.len() > keep {
                bars.pop_front();
            }
        }
    }

    pub fn last(&self, series: usize, inst: InstrumentId) -> Option<&StoredBar> {
        self.series.get(series)?.get(&inst)?.back()
    }

    pub fn field(&self, series: usize, inst: InstrumentId, field: BarField, back: usize) -> Value {
        let Some(bars) = self.series.get(series).and_then(|m| m.get(&inst)) else {
            return Value::Na;
        };
        let Some(stored) = bars.len().checked_sub(back + 1).and_then(|i| bars.get(i)) else {
            return Value::Na;
        };
        let b = &stored.bar;
        let n = match field {
            BarField::Open => b.open,
            BarField::High => b.high,
            BarField::Low => b.low,
            BarField::Close => b.close,
            BarField::Volume => b.volume,
            BarField::Oi => return b.oi.map_or(Value::Na, Value::Num),
            BarField::Hl2 => (b.high + b.low) / 2.0,
            BarField::Hlc3 => b.typical(),
            BarField::Ohlc4 => (b.open + b.high + b.low + b.close) / 4.0,
            BarField::Time => return Value::Time(stored.time),
        };
        if n.is_finite() {
            Value::Num(n)
        } else {
            Value::Na
        }
    }

    pub fn output(&self, node: usize, member: Option<InstrumentId>, output: usize) -> Value {
        self.nodes
            .get(node)
            .and_then(|m| m.get(&member))
            .and_then(|s| s.out.get(output))
            .cloned()
            .unwrap_or(Value::Na)
    }

    pub fn node_mut(
        &mut self,
        node: usize,
        member: Option<InstrumentId>,
        def: &NodeDef,
    ) -> Option<&mut NodeState> {
        let map = self.nodes.get_mut(node)?;
        Some(map.entry(member).or_insert_with(|| NodeState {
            indicator: indicators::build(&def.kind),
            out: vec![Value::Na; def.outputs.max(1)],
        }))
    }
}
