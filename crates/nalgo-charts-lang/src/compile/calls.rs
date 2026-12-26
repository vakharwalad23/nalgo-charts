//! Calls: argument binding, built-in dispatch and function signatures.

use super::{Clock, Compiler, Lowered, Scope, Symbol, suggest};
use crate::catalog::{self, FnSpec, Func, Param, ParamKind};
use crate::diag::Span;
use crate::ir::{Ex, GroupRef, LegRef, Ty, Value};
use crate::tree::{Expr, ExprKind, NamedArg};

/// A bound argument.
pub(crate) enum Bound {
    Value(Lowered),
    Num(f64),
    Choice(String),
    Series(usize),
    Leg(LegRef),
    Group(GroupRef),
    Absent,
}

impl Compiler<'_> {
    pub(crate) fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        named: &[NamedArg],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        if let Some(spec) = catalog::lookup(name) {
            if !self.check_indicator_function(spec, span) {
                for a in args {
                    self.lower(a, scope);
                }
                return Lowered::any();
            }
            return self.builtin(spec, args, named, span, scope);
        }
        match self.resolve(name, scope) {
            Some(Symbol::Define(item)) => self.define_call(name, item, args, named, span, scope),
            Some(Symbol::Indicator(item)) => {
                self.indicator_call(name, item, args, named, span, scope)
            }
            Some(other) => {
                self.error(
                    "not_a_function",
                    format!("`{name}` is {}, not a function", other.kind()),
                    span,
                );
                Lowered::any()
            }
            None => {
                let defines = self
                    .symbols
                    .iter()
                    .filter(|(_, s)| matches!(s, Symbol::Define(_)))
                    .map(|(n, _)| n.as_str());
                let names = catalog::FUNCTIONS.iter().map(|f| f.name).chain(defines);
                let hint = suggest(name, names)
                    .map(|s| format!("; did you mean `{s}`?"))
                    .unwrap_or_default();
                self.error(
                    "unknown_function",
                    format!("there is no function `{name}`{hint}"),
                    span,
                );
                Lowered::any()
            }
        }
    }

    /// Puts positional and named arguments in parameter order.
    fn bind<'e>(
        &mut self,
        spec: &FnSpec,
        args: &'e [Expr],
        named: &'e [NamedArg],
        span: Span,
    ) -> Option<Vec<Option<&'e Expr>>> {
        if spec.variadic {
            if !named.is_empty() {
                self.error(
                    "unknown_argument",
                    format!("{} takes values without names", spec.name),
                    span,
                );
                return None;
            }
            if args.len() < spec.params.len() {
                self.error(
                    "missing_argument",
                    format!("{} needs at least {} values", spec.name, spec.params.len()),
                    span,
                );
                return None;
            }
            return Some(args.iter().map(Some).collect());
        }
        if args.len() > spec.params.len() {
            self.error(
                "too_many_arguments",
                format!(
                    "{} takes at most {} arguments: {}",
                    spec.name,
                    spec.params.len(),
                    signature(spec)
                ),
                span,
            );
            return None;
        }
        let mut slots: Vec<Option<&Expr>> = spec.params.iter().map(|_| None).collect();
        for (slot, arg) in slots.iter_mut().zip(args) {
            *slot = Some(arg);
        }
        let mut ok = true;
        for arg in named {
            match spec.params.iter().position(|p| p.name == arg.name) {
                Some(i) if slots[i].is_some() => {
                    self.error(
                        "duplicate_argument",
                        format!("`{}` is given twice", arg.name),
                        arg.value.span,
                    );
                    ok = false;
                }
                Some(i) => slots[i] = Some(&arg.value),
                None => {
                    self.error(
                        "unknown_argument",
                        format!(
                            "{} has no argument `{}`: {}",
                            spec.name,
                            arg.name,
                            signature(spec)
                        ),
                        arg.value.span,
                    );
                    ok = false;
                }
            }
        }
        for (param, slot) in spec.params.iter().zip(&slots) {
            if slot.is_none() && !param.can_omit() {
                self.error(
                    "missing_argument",
                    format!("{} needs `{}`: {}", spec.name, param.name, signature(spec)),
                    span,
                );
                ok = false;
            }
        }
        ok.then_some(slots)
    }

    fn builtin(
        &mut self,
        spec: &FnSpec,
        args: &[Expr],
        named: &[NamedArg],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let Some(slots) = self.bind(spec, args, named, span) else {
            for a in args {
                self.lower(a, scope);
            }
            return Lowered::any();
        };
        match spec.func {
            Func::Top | Func::Bottom => return self.rank(spec, &slots, span, scope),
            Func::Held => return self.held(&slots, span, scope),
            Func::Size => return self.set_size(&slots, span, scope),
            Func::Member => {
                if scope.member.is_none() {
                    self.error(
                        "member_outside_event",
                        "member() is only known in rules on a universe series or a per-member leg",
                        span,
                    );
                    return Lowered::any();
                }
                return Lowered::new(
                    Ex::Call {
                        func: Func::Member,
                        args: Vec::new(),
                    },
                    Ty::Instrument,
                    Clock::dynamic(),
                );
            }
            _ => {}
        }
        let mut bounds = Vec::with_capacity(slots.len());
        let mut failed = false;
        for (i, slot) in slots.iter().enumerate() {
            let param = spec.params.get(i).or(spec.params.last());
            let Some(param) = param else { continue };
            match self.bind_arg(spec, param, *slot, scope) {
                Some(b) => bounds.push(b),
                None => failed = true,
            }
        }
        if failed {
            return Lowered::any();
        }
        if spec.stateful {
            self.stateful(spec, bounds, span)
        } else {
            self.pure(spec, bounds, span)
        }
    }

    fn bind_arg(
        &mut self,
        spec: &FnSpec,
        param: &Param,
        e: Option<&Expr>,
        scope: &Scope,
    ) -> Option<Bound> {
        let Some(e) = e else {
            return Some(match (param.default, param.default_text) {
                (Some(n), _) => Bound::Num(n),
                (None, Some(t)) => Bound::Choice(t.to_owned()),
                (None, None) => Bound::Absent,
            });
        };
        let what = format!("`{}` of {}", param.name, spec.name);
        match param.kind {
            ParamKind::Numeric | ParamKind::Bool | ParamKind::Instrument | ParamKind::Any => {
                let l = self.lower(e, scope);
                let ok = match param.kind {
                    ParamKind::Numeric => matches!(l.ty, Ty::Number | Ty::Percent | Ty::Any),
                    ParamKind::Bool => Ty::Bool.accepts(l.ty),
                    ParamKind::Instrument => Ty::Instrument.accepts(l.ty),
                    _ => !matches!(l.ty, Ty::Record | Ty::Members(_)),
                };
                if !ok {
                    let wants = match param.kind {
                        ParamKind::Numeric => "a number or percent",
                        ParamKind::Bool => "a bool",
                        ParamKind::Instrument => "an instrument",
                        _ => "a single value",
                    };
                    self.error(
                        "type_mismatch",
                        format!("{what} needs {wants}, found {}", l.ty.name()),
                        e.span,
                    );
                    return None;
                }
                Some(Bound::Value(l))
            }
            ParamKind::Length => {
                let min = usize::from(param.default != Some(0.0));
                self.const_count(e, &what, min, self.limits.history)
                    .map(|n| Bound::Num(n as f64))
            }
            ParamKind::Constant => {
                let l = self.lower(e, &Scope::default());
                match (l.ty, l.value()) {
                    (Ty::Number, Some(Value::Num(n))) => Some(Bound::Num(*n)),
                    (Ty::Any, _) => None,
                    _ => {
                        self.error(
                            "not_constant",
                            format!("{what} must be a fixed number"),
                            e.span,
                        );
                        None
                    }
                }
            }
            ParamKind::Duration => {
                let l = self.lower(e, &Scope::default());
                match l.value() {
                    Some(Value::Duration(d)) if *d > 0 && l.ty == Ty::Duration => {
                        Some(Bound::Num(*d as f64))
                    }
                    _ if l.ty == Ty::Any => None,
                    _ => {
                        self.error(
                            "type_mismatch",
                            format!("{what} must be a fixed duration such as 15m"),
                            e.span,
                        );
                        None
                    }
                }
            }
            ParamKind::Choice => {
                let l = self.lower(e, &Scope::default());
                match l.value() {
                    Some(Value::Text(t)) if param.choices.contains(&t.as_str()) => {
                        Some(Bound::Choice(t.clone()))
                    }
                    _ => {
                        self.error(
                            "unknown_choice",
                            format!("{what} is one of: {}", quoted(param.choices)),
                            e.span,
                        );
                        None
                    }
                }
            }
            ParamKind::Series => {
                if let ExprKind::Name { name } = &e.kind
                    && let Some(Symbol::Series(s)) = self.resolve(name, scope)
                {
                    if let Some(u) = self.series_universe.get(s).copied().flatten()
                        && !self.require_member(u, s, e.span, scope)
                    {
                        return None;
                    }
                    return Some(Bound::Series(s));
                }
                self.error(
                    "needs_series_name",
                    format!("{what} takes a series name, such as bars"),
                    e.span,
                );
                None
            }
            ParamKind::Leg | ParamKind::LegOrGroup | ParamKind::Group => {
                self.leg_arg(e, param.kind, true, scope)
            }
            ParamKind::Universe => {
                self.error(
                    "type_mismatch",
                    format!("{what} takes a universe name"),
                    e.span,
                );
                None
            }
        }
    }
}

fn quoted(choices: &[&str]) -> String {
    choices
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `name(a, b = 14)` for messages.
pub(crate) fn signature(spec: &FnSpec) -> String {
    let params: Vec<String> = spec
        .params
        .iter()
        .map(|p| match (p.default, p.default_text) {
            (Some(d), _) => format!("{} = {}", p.name, crate::printer::number(d)),
            (None, Some(t)) => format!("{} = \"{t}\"", p.name),
            _ if p.optional => format!("[{}]", p.name),
            _ => p.name.to_owned(),
        })
        .collect();
    let rest = if spec.variadic { ", ..." } else { "" };
    format!("{}({}{rest})", spec.name, params.join(", "))
}
