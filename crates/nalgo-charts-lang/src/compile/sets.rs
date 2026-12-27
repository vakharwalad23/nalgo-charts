//! Legs, groups and members named by arguments, universes, rankings, held sets and user functions.

use super::calls::Bound;
use super::{Binding, Clock, Compiler, Lowered, Scope, Symbol, suggest};
use crate::catalog::{FnSpec, Func, ParamKind};
use crate::diag::Span;
use crate::ir::{Arg, Ex, GroupRef, LegRef, MemberSel, Pick, Ty, Value};
use crate::tree::{Expr, ExprKind, Item, NamedArg};

impl Compiler<'_> {
    /// A leg or group named by an argument, with the member it means.
    pub(crate) fn leg_arg(
        &mut self,
        e: &Expr,
        kind: ParamKind,
        require: bool,
        scope: &Scope,
    ) -> Option<Bound> {
        let (name, member) = match &e.kind {
            ExprKind::Name { name } => (Some(name), None),
            ExprKind::Index { target, offset } => match &target.kind {
                ExprKind::Name { name } => (Some(name), Some(offset.as_ref())),
                _ => (None, None),
            },
            _ => (None, None),
        };
        let Some(name) = name else {
            self.error("expects_leg", "expected a leg or group name", e.span);
            return None;
        };
        match self.resolve(name, scope) {
            Some(Symbol::Leg(l)) if kind != ParamKind::Group => {
                let per = self.legs.get(l).and_then(|d| d.per);
                let member = self.member_sel(per, member, name, require, e.span, scope)?;
                Some(Bound::Leg(LegRef { leg: l, member }))
            }
            Some(Symbol::Group(g)) if kind != ParamKind::Leg => {
                let per = self.groups.get(g).and_then(|d| d.per);
                let member = self.member_sel(per, member, name, require, e.span, scope)?;
                Some(Bound::Group(GroupRef { group: g, member }))
            }
            Some(other) => {
                let wants = match kind {
                    ParamKind::Leg => "a leg",
                    ParamKind::Group => "a group",
                    _ => "a leg or group",
                };
                self.error(
                    "expects_leg",
                    format!("`{name}` is {}; this takes {wants}", other.kind()),
                    e.span,
                );
                None
            }
            None => {
                self.unknown_leg(name, e.span);
                None
            }
        }
    }

    pub(crate) fn unknown_leg(&mut self, name: &str, span: Span) {
        let names = self
            .legs
            .iter()
            .map(|l| l.name.as_str())
            .chain(self.groups.iter().map(|g| g.name.as_str()));
        let hint = suggest(name, names)
            .map(|s| format!("; did you mean `{s}`?"))
            .unwrap_or_default();
        self.error(
            "unknown_leg",
            format!(
                "no order names a leg or group `{name}` (with `as {name}` or `group {name}`){hint}"
            ),
            span,
        );
    }

    /// Which member of a per-member leg or group a reference means.
    pub(crate) fn member_sel(
        &mut self,
        per: Option<usize>,
        member: Option<&Expr>,
        name: &str,
        require: bool,
        span: Span,
        scope: &Scope,
    ) -> Option<MemberSel> {
        match (per, member) {
            (None, None) => Some(MemberSel::None),
            (None, Some(_)) => {
                self.error(
                    "not_per_member",
                    format!("`{name}` is not kept per member, so it takes no [member]"),
                    span,
                );
                None
            }
            (Some(_), Some(e)) => Some(MemberSel::Of(Box::new(self.instrument_arg(e, scope)))),
            (Some(u), None) if scope.binds(u) => Some(MemberSel::Current),
            (Some(_), None) if !require => Some(MemberSel::None),
            (Some(u), None) => {
                let universe = self
                    .universes
                    .get(u)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                self.error(
                    "leg_needs_member",
                    format!("`{name}` is kept per member of {universe}; write {name}[x] for a member x, or use it inside a loop over {universe}"),
                    span,
                );
                None
            }
        }
    }

    fn universe_name(&mut self, e: Option<&Expr>, span: Span, scope: &Scope) -> Option<usize> {
        if let Some(e) = e
            && let ExprKind::Name { name } = &e.kind
            && let Some(Symbol::Universe(u)) = self.resolve(name, scope)
        {
            return Some(u);
        }
        self.error(
            "not_a_universe",
            "expected a universe name",
            e.map_or(span, |e| e.span),
        );
        None
    }

    pub(super) fn rank(
        &mut self,
        spec: &FnSpec,
        slots: &[Option<&Expr>],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let n = slots
            .first()
            .copied()
            .flatten()
            .and_then(|e| self.const_count(e, "the count", 1, self.limits.members));
        let universe = self.universe_name(slots.get(1).copied().flatten(), span, scope);
        let (Some(n), Some(u)) = (n, universe) else {
            return Lowered::any();
        };
        let Some(by_expr) = slots.get(2).copied().flatten() else {
            return Lowered::any();
        };
        let by = self.lower(by_expr, &scope.with_member(u));
        if !matches!(by.ty, Ty::Number | Ty::Percent | Ty::Any) {
            self.error(
                "type_mismatch",
                format!("`by` ranks by a number or percent, found {}", by.ty.name()),
                by_expr.span,
            );
            return Lowered::any();
        }
        let pick = Pick::Rank {
            n: Box::new(Ex::Const(Value::Num(n as f64))),
            by: Box::new(by.ex),
            highest: spec.func == Func::Top,
        };
        Lowered::new(
            Ex::Members { universe: u, pick },
            Ty::Members(u),
            Clock::dynamic(),
        )
    }

    pub(super) fn held(&mut self, slots: &[Option<&Expr>], span: Span, scope: &Scope) -> Lowered {
        let Some(u) = self.universe_name(slots.first().copied().flatten(), span, scope) else {
            return Lowered::any();
        };
        Lowered::new(
            Ex::Members {
                universe: u,
                pick: Pick::Held,
            },
            Ty::Members(u),
            Clock::dynamic(),
        )
    }

    pub(super) fn set_size(
        &mut self,
        slots: &[Option<&Expr>],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let Some(e) = slots.first().copied().flatten() else {
            return Lowered::any();
        };
        let set = self.lower(e, scope);
        match set.ty {
            Ty::Members(_) => Lowered::new(
                Ex::Call {
                    func: Func::Size,
                    args: vec![Arg::Value(set.ex)],
                },
                Ty::Number,
                Clock::dynamic(),
            ),
            Ty::Any => Lowered::any(),
            other => {
                self.error(
                    "type_mismatch",
                    format!(
                        "size counts a universe or a set such as held(u), found {}",
                        other.name()
                    ),
                    span,
                );
                Lowered::any()
            }
        }
    }

    pub(super) fn define_call(
        &mut self,
        name: &str,
        item: usize,
        args: &[Expr],
        named: &[NamedArg],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let tree = self.tree;
        let Some(Item::Define { params, body, .. }) = tree.items.get(item) else {
            return Lowered::any();
        };
        if !named.is_empty() {
            self.error(
                "unknown_argument",
                format!("`{name}` takes its arguments in order, without names"),
                span,
            );
            return Lowered::any();
        }
        if args.len() != params.len() {
            self.error(
                "wrong_argument_count",
                format!(
                    "`{name}` takes {} arguments, given {}",
                    params.len(),
                    args.len()
                ),
                span,
            );
            return Lowered::any();
        }
        if self.define_stack.iter().any(|n| n == name) {
            self.error(
                "recursive_define",
                format!("`{name}` calls itself; functions cannot recurse"),
                span,
            );
            return Lowered::any();
        }
        let mut locals = Vec::with_capacity(params.len());
        for (param, arg) in params.iter().zip(args) {
            let alias = match &arg.kind {
                ExprKind::Name { name }
                    if scope.lookup(name).is_none()
                        || matches!(scope.lookup(name), Some(Binding::Alias(_))) =>
                {
                    match self.resolve(name, scope) {
                        Some(
                            s @ (Symbol::Series(_)
                            | Symbol::Leg(_)
                            | Symbol::Group(_)
                            | Symbol::Universe(_)),
                        ) => Some(s),
                        _ => None,
                    }
                }
                _ => None,
            };
            let binding = match alias {
                Some(symbol) => Binding::Alias(symbol),
                None => Binding::Value(self.lower(arg, scope)),
            };
            locals.push((param.clone(), binding));
        }
        let inner = Scope {
            locals,
            bound: scope.bound.clone(),
            member: scope.member,
        };
        self.define_stack.push(name.to_owned());
        let out = self.lower(body, &inner);
        self.define_stack.pop();
        out
    }
}
