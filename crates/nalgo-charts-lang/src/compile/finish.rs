//! The last pass: unused names, whole-strategy warnings, series warm-up, and the program.

use super::{Compiled, Compiler, Requirements, Scope};
use crate::diag::Diagnostics;
use crate::ir::{InstrumentKind, Program};
use crate::tree::Item;

impl Compiler<'_> {
    pub(crate) fn finish(mut self) -> Compiled {
        self.check_unused();
        if self.rules.is_empty() && !self.is_indicator() {
            self.warn(
                "no_rules",
                "the strategy has no rules, so it never trades",
                self.tree.span,
            );
        }
        if self.intraday_orders > 0 && self.schedule.square_off.is_none() {
            self.warn(
                "no_square_off",
                "intraday orders without a square_off time are closed by the broker on its own schedule; add square_off to the schedule",
                self.tree.span,
            );
        }
        for node in &self.nodes {
            for t in &node.triggers {
                if let Some(series) = self.series.get_mut(*t) {
                    series.warmup = series.warmup.max(node.warmup);
                }
            }
        }
        for series in &mut self.series {
            series.warmup = series.warmup.max(series.keep);
        }
        let primary = self
            .instruments
            .iter()
            .position(|i| matches!(i.kind, InstrumentKind::Fixed { .. }));
        let program = (!self.diags.has_errors()).then(|| Program {
            name: self.tree.name.clone(),
            capital: self.capital,
            product: self.product,
            inputs: std::mem::take(&mut self.inputs),
            instruments: std::mem::take(&mut self.instruments),
            universes: std::mem::take(&mut self.universes),
            series: std::mem::take(&mut self.series),
            nodes: std::mem::take(&mut self.nodes),
            vars: std::mem::take(&mut self.vars),
            legs: std::mem::take(&mut self.legs),
            groups: std::mem::take(&mut self.groups),
            rules: std::mem::take(&mut self.rules),
            schedule: std::mem::take(&mut self.schedule),
            risk: std::mem::take(&mut self.risk),
            loop_slots: self.loop_slots,
            primary,
            max_orders: self.limits.orders_per_evaluation,
            chart: self.chart.take(),
        });
        let requirements = program.as_ref().map(Requirements::of);
        Compiled {
            program,
            requirements,
            diagnostics: Diagnostics(self.diags.sorted()),
        }
    }

    fn check_unused(&mut self) {
        let tree = self.tree;
        for (index, item) in tree.items.iter().enumerate().skip(self.copied) {
            let (name, span, what) = match item {
                Item::Input(i) => (&i.name, i.span, "input"),
                Item::Instrument { name, span, .. } => (name, *span, "instrument"),
                Item::Future { name, span, .. } | Item::Option { name, span, .. } => {
                    (name, *span, "selector")
                }
                Item::Universe { name, span, .. } => (name, *span, "universe"),
                Item::Series { name, span, .. } => (name, *span, "series"),
                Item::Var(v) => (&v.name, v.span, "var"),
                Item::Let { name, span, value } => {
                    if !self.used.contains(name) {
                        self.push(format!("items[{index}]"));
                        self.check_detached(value);
                        self.warn(
                            "unused_name",
                            format!("the let `{name}` is never used"),
                            *span,
                        );
                        self.pop();
                    }
                    continue;
                }
                Item::Define { name, span, .. } => {
                    if !self.used.contains(name) {
                        self.push(format!("items[{index}]"));
                        self.warn(
                            "unused_name",
                            format!(
                                "the function `{name}` is never called, so its body is not checked"
                            ),
                            *span,
                        );
                        self.pop();
                    }
                    continue;
                }
                _ => continue,
            };
            if !self.used.contains(name) {
                self.push(format!("items[{index}]"));
                self.warn(
                    "unused_name",
                    format!("the {what} `{name}` is never used"),
                    span,
                );
                self.pop();
            }
        }
    }

    /// Checks an unused let for errors without keeping the nodes it would add.
    fn check_detached(&mut self, value: &crate::tree::Expr) {
        let nodes = self.nodes.len();
        let keeps: Vec<usize> = self.series.iter().map(|s| s.keep).collect();
        let scope = Scope {
            locals: Vec::new(),
            bound: (0..self.universes.len()).collect(),
            member: (!self.universes.is_empty()).then_some(0),
        };
        self.lower(value, &scope);
        self.nodes.truncate(nodes);
        self.node_ready.truncate(nodes);
        self.node_keys.retain(|_, i| *i < nodes);
        for (series, keep) in self.series.iter_mut().zip(keeps) {
            series.keep = keep;
        }
    }
}
