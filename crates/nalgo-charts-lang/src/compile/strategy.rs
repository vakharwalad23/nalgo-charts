//! What the checker keeps for a strategy, and the check of one that uses saved indicators.

use std::collections::HashMap;

use super::decls::bump;
use super::{Compiled, Compiler, Context, InputValues, Limits, Scope, Symbol};
use crate::diag::Span;
use crate::ir::{GroupDef, InstrumentDef, LegDef, RiskIr, ScheduleIr, Ty, UniverseDef, Value};
use crate::tree::{Item, Product, Var};

/// Compile state only a strategy has.
#[derive(Default)]
pub(crate) struct StrategyState {
    pub(crate) instruments: Vec<InstrumentDef>,
    pub(crate) universes: Vec<UniverseDef>,
    /// The universe each series is kept per member of, by series.
    pub(crate) series_universe: Vec<Option<usize>>,
    pub(crate) legs: Vec<LegDef>,
    pub(crate) groups: Vec<GroupDef>,
    pub(crate) unnamed_legs: HashMap<(usize, usize), usize>,
    pub(crate) rule_item: usize,
    pub(crate) rule_orders: usize,
    pub(crate) capital: Option<f64>,
    pub(crate) product: Product,
    pub(crate) orders: usize,
    pub(crate) intraday_orders: usize,
    pub(crate) schedule: ScheduleIr,
    pub(crate) risk: RiskIr,
    /// Calls of used indicators and the copies they read.
    pub(crate) instances: crate::uses::Instances,
    /// Leading items copied from used indicators, which the user did not write.
    pub(crate) copied: usize,
}

/// Compiles a tree with its used indicators copied in, reporting copied findings at the
/// `use indicator` line that brought them.
pub(crate) fn compile_expanded(
    expanded: &crate::uses::Expanded,
    inputs: &InputValues,
    limits: &Limits,
) -> Compiled {
    let mut compiler = Compiler::new(&expanded.tree, limits, &Context::default());
    compiler.strategy.instances = expanded.instances.clone();
    compiler.strategy.copied = expanded.origin.len();
    compiler.run(inputs);
    let mut compiled = compiler.finish();
    for d in &mut compiled.diagnostics.0 {
        d.path = own_path(&d.path, &expanded.origin);
    }
    compiled
}

// `items[N]...` of the expanded tree as a path of the tree the user wrote
fn own_path(path: &str, origin: &[usize]) -> String {
    let Some(rest) = path.strip_prefix("items[") else {
        return path.to_owned();
    };
    let Some((number, tail)) = rest.split_once(']') else {
        return path.to_owned();
    };
    let Ok(n) = number.parse::<usize>() else {
        return path.to_owned();
    };
    match origin.get(n) {
        Some(item) => format!("items[{item}]"),
        None => format!("items[{}]{tail}", n - origin.len()),
    }
}

/// How many of each strategy item were declared.
#[derive(Default)]
pub(super) struct Counted {
    instruments: usize,
    universes: usize,
    schedules: usize,
    risks: usize,
}

impl Compiler<'_> {
    /// The name an item only a strategy has declares.
    pub(super) fn strategy_name_of<'t>(
        &mut self,
        item: &'t Item,
        index: usize,
        counted: &mut Counted,
        seen: &mut Vec<&'static str>,
    ) -> Option<(&'t String, Symbol, Span)> {
        match item {
            Item::Instrument { name, span, .. }
            | Item::Future { name, span, .. }
            | Item::Option { name, span, .. } => Some((
                name,
                Symbol::Instrument(bump(&mut counted.instruments)),
                *span,
            )),
            Item::Universe { name, span, .. } => {
                Some((name, Symbol::Universe(bump(&mut counted.universes)), *span))
            }
            Item::Capital { span, .. } => {
                self.once(seen, "capital", *span);
                None
            }
            Item::Product { span, .. } => {
                self.once(seen, "product", *span);
                None
            }
            Item::Schedule { span, .. } => {
                counted.schedules += 1;
                if counted.schedules > 1 {
                    self.error(
                        "duplicate_block",
                        "only one `schedule` block is allowed",
                        *span,
                    );
                }
                None
            }
            Item::Risk { span, .. } => {
                counted.risks += 1;
                if counted.risks > 1 {
                    self.error("duplicate_block", "only one `risk` block is allowed", *span);
                }
                None
            }
            Item::UseIndicator { alias, span, .. } => {
                Some((alias, Symbol::Indicator(index), *span))
            }
            _ => None,
        }
    }

    pub(super) fn check_counted(&mut self, counted: &Counted) {
        let (count, limit) = (counted.instruments, self.limits.instruments);
        if count > limit {
            self.error(
                "too_many",
                format!("{count} instruments and selectors; at most {limit} are allowed"),
                Span::default(),
            );
        }
    }

    /// Warnings about a whole strategy.
    pub(super) fn check_strategy(&mut self) {
        if self.rules.is_empty() && !self.is_indicator() {
            self.warn(
                "no_rules",
                "the strategy has no rules, so it never trades",
                self.tree.span,
            );
        }
        if self.strategy.intraday_orders > 0 && self.strategy.schedule.square_off.is_none() {
            self.warn(
                "no_square_off",
                "intraday orders without a square_off time are closed by the broker on its own schedule; add square_off to the schedule",
                self.tree.span,
            );
        }
    }

    /// Capital and product.
    pub(super) fn strategy_setting(&mut self, item: &Item) {
        match item {
            Item::Capital { value, span } => {
                let l = self.lower(value, &Scope::default());
                match (l.ty, l.value()) {
                    (Ty::Number, Some(Value::Num(n))) if *n > 0.0 => {
                        self.strategy.capital = Some(*n)
                    }
                    (Ty::Any, _) => {}
                    _ => self.error(
                        "capital_not_positive",
                        "capital must be a fixed amount above zero",
                        *span,
                    ),
                }
            }
            Item::Product { product, .. } => self.strategy.product = *product,
            _ => {}
        }
    }

    /// The universe a var is kept per member of.
    pub(super) fn var_universe(&mut self, var: &Var) -> Option<usize> {
        var.per.as_ref().and_then(|name| {
            self.used.insert(name.clone());
            match self.symbols.get(name) {
                Some(Symbol::Universe(u)) => Some(*u),
                _ => {
                    self.error(
                        "not_a_universe",
                        format!("`per` names a universe; `{name}` is not one"),
                        var.span,
                    );
                    None
                }
            }
        })
    }
}
