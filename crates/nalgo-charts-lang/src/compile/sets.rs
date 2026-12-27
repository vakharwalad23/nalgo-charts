//! Legs, groups and members named by arguments, universes, rankings and held sets.

use super::calls::Bound;
use super::{Clock, Compiler, Lowered, Scope, Symbol, suggest};
use crate::catalog::{FnSpec, Func, ParamKind};
use crate::diag::Span;
use crate::ir::{Arg, Ex, GroupRef, LegRef, MemberSel, Pick, Ty, Value};
use crate::tree::{Expr, ExprKind};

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
                let per = self.strategy.legs.get(l).and_then(|d| d.per);
                let member = self.member_sel(per, member, name, require, e.span, scope)?;
                Some(Bound::Leg(LegRef { leg: l, member }))
            }
            Some(Symbol::Group(g)) if kind != ParamKind::Leg => {
                let per = self.strategy.groups.get(g).and_then(|d| d.per);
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
            .strategy
            .legs
            .iter()
            .map(|l| l.name.as_str())
            .chain(self.strategy.groups.iter().map(|g| g.name.as_str()));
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
                    .strategy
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

    /// Whether the scope has a current member of `universe`, reporting when it does not.
    pub(crate) fn require_member(
        &mut self,
        universe: usize,
        series: usize,
        span: Span,
        scope: &Scope,
    ) -> bool {
        if scope.binds(universe) {
            return true;
        }
        let u = self
            .strategy
            .universes
            .get(universe)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        let s = self
            .series
            .get(series)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        self.error(
            "universe_outside_loop",
            format!("`{s}` has one series per member of {u}; read it inside `for x in {u}`, in a ranking `by:`, or in `on bar {s}`"),
            span,
        );
        false
    }

    pub(super) fn var_value(
        &mut self,
        name: &str,
        v: usize,
        of: Option<Ex>,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let Some(def) = self.vars.get(v) else {
            return Lowered::any();
        };
        let (ty, per) = (def.ty, def.per);
        let ex = match (per, of) {
            (Some(_), Some(member)) => Ex::VarOf(v, Box::new(member)),
            (Some(u), None) if !scope.binds(u) => {
                let universe = self
                    .strategy
                    .universes
                    .get(u)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                self.error(
                    "var_needs_member",
                    format!("`{name}` is kept per member of {universe}; read it inside a loop over {universe} or as {name}[member]"),
                    span,
                );
                return Lowered::any();
            }
            (_, _) => Ex::Var(v),
        };
        Lowered::new(ex, ty, Clock::dynamic())
    }

    /// A call that ranks, counts or names members; `None` for any other function.
    pub(super) fn set_call(
        &mut self,
        spec: &FnSpec,
        slots: &[Option<&Expr>],
        span: Span,
        scope: &Scope,
    ) -> Option<Lowered> {
        Some(match spec.func {
            Func::Top | Func::Bottom => self.rank(spec, slots, span, scope),
            Func::Held => self.held(slots, span, scope),
            Func::Size => self.set_size(slots, span, scope),
            Func::Member => {
                if scope.member.is_none() {
                    self.error(
                        "member_outside_event",
                        "member() is only known in rules on a universe series or a per-member leg",
                        span,
                    );
                    return Some(Lowered::any());
                }
                Lowered::new(
                    Ex::Call {
                        func: Func::Member,
                        args: Vec::new(),
                    },
                    Ty::Instrument,
                    Clock::dynamic(),
                )
            }
            _ => return None,
        })
    }

    /// An instrument-valued argument.
    pub(crate) fn instrument_arg(&mut self, e: &Expr, scope: &Scope) -> Ex {
        let l = self.lower(e, scope);
        if !Ty::Instrument.accepts(l.ty) {
            self.error(
                "type_mismatch",
                format!("expected an instrument, found {}", l.ty.name()),
                e.span,
            );
        }
        l.ex
    }

    /// Whether an expression reads series of more than one universe, reporting when it does.
    pub(super) fn has_mixed_universes(&mut self, clock: &Clock, what: &str, span: Span) -> bool {
        let mixed = clock.universes.len() > 1;
        if mixed {
            self.error(
                "mixed_universes",
                format!(
                    "{what} reads series of two universes; one value per member needs one universe"
                ),
                span,
            );
        }
        mixed
    }
}
