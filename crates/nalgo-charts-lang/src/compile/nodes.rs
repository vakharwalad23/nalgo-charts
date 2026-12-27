//! Stateful nodes and pure built-in functions: clocks, warmup and constant folding.

use super::calls::Bound;
use super::{Clock, Compiler, Lowered, types, warmup};
use crate::catalog::{self, Category, FnSpec, Func, Returns};
use crate::diag::Span;
use crate::ir::{Arg, Ex, NodeDef, NodeKind, Ty, Value};
use crate::ops;
use crate::tree::Timeframe;

impl Compiler<'_> {
    pub(super) fn stateful(&mut self, spec: &FnSpec, bounds: Vec<Bound>, span: Span) -> Lowered {
        let (mut inputs, mut consts, mut choices, mut bars) =
            (Vec::new(), Vec::new(), Vec::new(), None);
        for b in bounds {
            match b {
                Bound::Value(l) => inputs.push(l),
                Bound::Num(n) => consts.push(n),
                Bound::Choice(c) => choices.push(c),
                Bound::Series(s) => bars = Some(s),
                Bound::Absent => {}
                #[cfg(feature = "strategy")]
                Bound::Leg(_) | Bound::Group(_) => {}
            }
        }
        if let Some(s) = bars {
            let tf = self.series.get(s).map(|d| d.timeframe);
            if warmup::needs_sessions(spec.func)
                && tf.is_some_and(|tf| tf.rank() > Timeframe::DAY.rank())
            {
                self.error(
                    "needs_intraday_series",
                    format!(
                        "{} works on sessions; give it a series of 1d or shorter",
                        spec.name
                    ),
                    span,
                );
                return Lowered::any();
            }
            if warmup::needs_intraday(spec.func)
                && tf.is_none_or(|tf| tf.rank() >= Timeframe::DAY.rank())
            {
                self.error(
                    "needs_intraday_series",
                    format!("{} needs a series shorter than a day", spec.name),
                    span,
                );
                return Lowered::any();
            }
        }
        let (ty, fields) = match spec.returns {
            Returns::SameAsFirst => (
                inputs.first().map_or(
                    Ty::Number,
                    |l| if l.ty == Ty::Any { Ty::Number } else { l.ty },
                ),
                &[][..],
            ),
            Returns::Percent => (Ty::Percent, &[][..]),
            Returns::Bool => (Ty::Bool, &[][..]),
            Returns::Record(fields) => (Ty::Record, fields),
            _ => (Ty::Number, &[][..]),
        };
        if matches!(
            spec.func,
            Func::CrossesAbove | Func::CrossesBelow | Func::Crosses | Func::Correlation
        ) && let [a, b, ..] = inputs.as_slice()
            && types::unify(a, b).is_none()
        {
            self.error(
                "percent_vs_number",
                format!(
                    "{} compares a percent with a number; write 2% for two percent",
                    spec.name
                ),
                span,
            );
            return Lowered::any();
        }
        let kind = NodeKind::Func {
            func: spec.func,
            consts,
            choices,
        };
        self.node(kind, inputs, bars, ty, fields, span)
    }

    /// Adds (or reuses) a stateful node updated on its fastest series.
    pub(crate) fn node(
        &mut self,
        kind: NodeKind,
        inputs: Vec<Lowered>,
        bars: Option<usize>,
        ty: Ty,
        fields: &'static [&'static str],
        span: Span,
    ) -> Lowered {
        let what = match &kind {
            NodeKind::Func { func, .. } => catalog::spec(*func).map_or("this function", |s| s.name),
            NodeKind::History(_) => "history",
        };
        let mut clock = Clock::default();
        let (mut ready_in, mut settle_in) = (1usize, 1usize);
        for l in &inputs {
            clock.merge(&l.clock);
            ready_in = ready_in.max(l.ready);
            settle_in = settle_in.max(l.settle);
        }
        if let Some(s) = bars {
            clock.series.insert(s);
            #[cfg(feature = "strategy")]
            if let Some(u) = self.strategy.series_universe.get(s).copied().flatten() {
                clock.universes.insert(u);
            }
        }
        if clock.dynamic {
            self.error(
                "needs_series",
                format!("the inputs of {what} must come from series; vars and the time change between bars, so keep such values in a var"),
                span,
            );
            return Lowered::any();
        }
        let Some(fastest) = clock
            .series
            .iter()
            .filter_map(|s| self.series.get(*s))
            .map(|d| d.timeframe.rank())
            .min()
        else {
            self.error(
                "needs_series",
                format!("{what} needs an input from a series, such as bars.close"),
                span,
            );
            return Lowered::any();
        };
        #[cfg(feature = "strategy")]
        if self.has_mixed_universes(&clock, what, span) {
            return Lowered::any();
        }
        let triggers: Vec<usize> = clock
            .series
            .iter()
            .copied()
            .filter(|s| {
                self.series
                    .get(*s)
                    .is_some_and(|d| d.timeframe.rank() == fastest)
            })
            .collect();
        self.check_uneven(&clock, span);
        let tf = triggers
            .first()
            .and_then(|s| self.series.get(*s))
            .map_or(Timeframe::DAY, |d| d.timeframe);
        let (own_ready, own_settle) = match &kind {
            // An indicator starts at whatever bar the chart holds first, so no session is loaded
            // for it; these functions keep one value a session, however short its bars are
            NodeKind::Func { func, .. } if self.is_indicator() && warmup::needs_sessions(*func) => {
                (1, 1)
            }
            _ => warmup::own(&kind, tf),
        };
        let ready = own_ready + ready_in - 1;
        let settle = own_settle.max(own_ready) + settle_in - 1;
        if settle > self.limits.history {
            self.error(
                "warmup_too_long",
                format!(
                    "{what} needs {settle} bars of history; at most {} are loaded",
                    self.limits.history
                ),
                span,
            );
            return Lowered::any();
        }
        let def = NodeDef {
            kind,
            inputs: inputs.iter().map(|l| l.ex.clone()).collect(),
            bars,
            triggers,
            #[cfg(feature = "strategy")]
            universe: clock.universes.iter().next().copied(),
            outputs: fields.len().max(1),
            warmup: settle,
            span,
        };
        let key = format!("{:?}|{:?}|{:?}", def.kind, def.inputs, def.bars);
        #[cfg(feature = "strategy")]
        let key = format!("{key}|{:?}", def.universe);
        let index = match self.node_keys.get(&key) {
            Some(i) => *i,
            None => {
                self.nodes.push(def);
                self.node_ready.push((ready, settle));
                self.node_keys.insert(key, self.nodes.len() - 1);
                self.nodes.len() - 1
            }
        };
        let mut out = Lowered::new(
            Ex::Node {
                node: index,
                output: 0,
            },
            ty,
            clock,
        );
        out.fields = fields;
        out.ready = ready;
        out.settle = settle;
        out
    }

    fn check_uneven(&mut self, clock: &Clock, span: Span) {
        let lengths: Vec<i64> = clock
            .series
            .iter()
            .filter_map(|s| self.series.get(*s))
            .filter_map(|d| d.timeframe.intraday_ms())
            .collect();
        let (Some(min), Some(max)) = (lengths.iter().min(), lengths.iter().max()) else {
            return;
        };
        if lengths.iter().any(|s| s % min != 0) && self.uneven_warned.insert(format!("{min}-{max}"))
        {
            self.warn("uneven_clocks", "series whose timeframes do not divide each other close at different moments; the slower one is read at its last close", span);
        }
    }

    pub(super) fn pure(&mut self, spec: &FnSpec, bounds: Vec<Bound>, span: Span) -> Lowered {
        let mut clock = if spec.category.changes_between_bars() {
            Clock::dynamic()
        } else {
            Clock::default()
        };
        let mut args = Vec::with_capacity(bounds.len());
        let mut values: Vec<Lowered> = Vec::new();
        let mut consts = Vec::new();
        let mut all_const = true;
        for b in bounds {
            let arg = match b {
                Bound::Value(l) => {
                    clock.merge(&l.clock);
                    if let Some(v) = l.value() {
                        consts.push(v.clone());
                    } else {
                        all_const = false;
                    }
                    let arg = Arg::Value(l.ex.clone());
                    values.push(l);
                    arg
                }
                Bound::Num(n) => {
                    consts.push(Value::Num(n));
                    Arg::Value(Ex::Const(Value::Num(n)))
                }
                Bound::Choice(c) => Arg::Value(Ex::Const(Value::Text(c))),
                #[cfg(feature = "strategy")]
                Bound::Leg(l) => {
                    clock.dynamic = true;
                    Arg::Leg(l)
                }
                #[cfg(feature = "strategy")]
                Bound::Group(g) => {
                    clock.dynamic = true;
                    Arg::Group(g)
                }
                Bound::Series(_) | Bound::Absent => Arg::Absent,
            };
            args.push(arg);
        }
        let ty = match spec.returns {
            Returns::SameAsFirst => {
                let mut ty = values.first().map_or(Ty::Number, |l| l.ty);
                if matches!(spec.func, Func::Min | Func::Max | Func::Clamp) {
                    for pair in values.windows(2) {
                        match types::unify(&pair[0], &pair[1]) {
                            Some(t) if t != Ty::Any => ty = t,
                            Some(_) => {}
                            None => {
                                self.error(
                                    "percent_vs_number",
                                    format!(
                                        "{} mixes percents and numbers; write 2% for two percent",
                                        spec.name
                                    ),
                                    span,
                                );
                                return Lowered::any();
                            }
                        }
                    }
                }
                ty
            }
            Returns::Number => Ty::Number,
            Returns::Percent => Ty::Percent,
            Returns::Bool => Ty::Bool,
            Returns::Time => Ty::Time,
            Returns::Date => Ty::Date,
            #[cfg(feature = "strategy")]
            Returns::Instrument => Ty::Instrument,
            #[cfg(feature = "strategy")]
            Returns::Universe => Ty::Any,
            Returns::Record(_) => Ty::Any,
        };
        if spec.category == Category::Math
            && all_const
            && let Some(v) = ops::math(spec.func, &consts)
        {
            return Lowered::constant(v, ty);
        }
        let mut out = Lowered::new(
            Ex::Call {
                func: spec.func,
                args,
            },
            ty,
            clock,
        );
        for v in &values {
            out = out.with_history(v);
        }
        out
    }
}
