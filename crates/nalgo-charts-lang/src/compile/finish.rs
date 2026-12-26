//! The last pass: unused names, series warm-up, and the program.

#[cfg(feature = "strategy")]
use super::Requirements;
use super::{Compiled, Compiler, Scope};
use crate::diag::Diagnostics;
#[cfg(feature = "strategy")]
use crate::ir::InstrumentKind;
use crate::ir::Program;
use crate::tree::Item;

impl Compiler<'_> {
    pub(crate) fn finish(mut self) -> Compiled {
        self.check_unused();
        #[cfg(feature = "strategy")]
        self.check_strategy();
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
        #[cfg(feature = "strategy")]
        let primary = self
            .strategy
            .instruments
            .iter()
            .position(|i| matches!(i.kind, InstrumentKind::Fixed { .. }));
        let program = (!self.diags.has_errors()).then(|| Program {
            name: self.tree.name.clone(),
            #[cfg(feature = "strategy")]
            capital: self.strategy.capital,
            #[cfg(feature = "strategy")]
            product: self.strategy.product,
            inputs: std::mem::take(&mut self.inputs),
            #[cfg(feature = "strategy")]
            instruments: std::mem::take(&mut self.strategy.instruments),
            #[cfg(feature = "strategy")]
            universes: std::mem::take(&mut self.strategy.universes),
            series: std::mem::take(&mut self.series),
            nodes: std::mem::take(&mut self.nodes),
            vars: std::mem::take(&mut self.vars),
            #[cfg(feature = "strategy")]
            legs: std::mem::take(&mut self.strategy.legs),
            #[cfg(feature = "strategy")]
            groups: std::mem::take(&mut self.strategy.groups),
            rules: std::mem::take(&mut self.rules),
            #[cfg(feature = "strategy")]
            schedule: std::mem::take(&mut self.strategy.schedule),
            #[cfg(feature = "strategy")]
            risk: std::mem::take(&mut self.strategy.risk),
            loop_slots: self.loop_slots,
            #[cfg(feature = "strategy")]
            primary,
            #[cfg(feature = "strategy")]
            max_orders: self.limits.orders_per_evaluation,
            chart: self.chart.take(),
        });
        #[cfg(feature = "strategy")]
        let requirements = program.as_ref().map(Requirements::of);
        Compiled {
            program,
            #[cfg(feature = "strategy")]
            requirements,
            diagnostics: Diagnostics(self.diags.sorted()),
        }
    }

    fn check_unused(&mut self) {
        let tree = self.tree;
        #[cfg(feature = "strategy")]
        let copied = self.strategy.copied;
        #[cfg(not(feature = "strategy"))]
        let copied = 0;
        for (index, item) in tree.items.iter().enumerate().skip(copied) {
            let (name, span, what) = match item {
                Item::Input(i) => (&i.name, i.span, "input"),
                #[cfg(feature = "strategy")]
                Item::Instrument { name, span, .. } => (name, *span, "instrument"),
                #[cfg(feature = "strategy")]
                Item::Future { name, span, .. } | Item::Option { name, span, .. } => {
                    (name, *span, "selector")
                }
                #[cfg(feature = "strategy")]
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
            #[cfg(feature = "strategy")]
            bound: (0..self.strategy.universes.len()).collect(),
            #[cfg(feature = "strategy")]
            member: (!self.strategy.universes.is_empty()).then_some(0),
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
