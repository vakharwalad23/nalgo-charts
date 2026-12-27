//! Statements: orders, exits, changes to legs, state, messages and control flow.

use super::calls::Bound;
use super::{Binding, Compiler, Lowered, Scope, Symbol};
use crate::catalog::ParamKind;
use crate::diag::Span;
use crate::ir::{
    ChangeIr, ExitTargetIr, InstrumentKind, LegRef, MemberSel, NotifyPart, St, Ty, Value,
};
use crate::parser::parse_expr;
use crate::tree::{Branch, Change, ExitTarget, Expr, ExprKind, Quantity, QuantityKind, Stmt};

impl Compiler<'_> {
    pub(crate) fn body(&mut self, body: &[Stmt], scope: &Scope) -> Vec<St> {
        let mut out = Vec::with_capacity(body.len());
        for (i, stmt) in body.iter().enumerate() {
            self.push(format!("body[{i}]"));
            if let Some(st) = self.stmt(stmt, scope) {
                out.push(st);
            }
            self.pop();
        }
        out
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &Scope) -> Option<St> {
        if !self.check_indicator_stmt(stmt, stmt_span(stmt)) {
            return None;
        }
        Some(match stmt {
            Stmt::Comment { .. } => return None,
            Stmt::Order(order) => return self.order(order, scope),
            Stmt::Exit {
                target,
                limit,
                qty,
                span,
            } => {
                let target = self.exit_target(target, scope)?;
                let limit = limit
                    .as_ref()
                    .map(|e| self.typed(e, Ty::Number, "the exit limit price", scope));
                let qty = qty.as_ref().map(|q| self.quantity(q, scope));
                St::Exit {
                    target,
                    limit,
                    qty,
                    span: *span,
                }
            }
            Stmt::Cancel { leg, span } => St::Cancel(self.leg_ref(leg, scope)?, *span),
            Stmt::Modify { leg, changes, span } => {
                let leg = self.leg_ref(leg, scope)?;
                let mut out = Vec::with_capacity(changes.len());
                for change in changes {
                    out.push(match change {
                        Change::StopLoss { spec } => {
                            ChangeIr::StopLoss(self.spec(spec, false, scope))
                        }
                        Change::Target { spec } => ChangeIr::Target(self.spec(spec, false, scope)),
                        Change::Trail { trail } => ChangeIr::Trail(self.trail(trail, false, scope)),
                        Change::Limit { price } => {
                            ChangeIr::Limit(self.typed(price, Ty::Number, "the limit price", scope))
                        }
                    });
                }
                St::Modify(leg, out, *span)
            }
            Stmt::Protect {
                group,
                stop_loss,
                target,
                trail,
                span,
            } => {
                let group = match self.leg_arg(group, ParamKind::Group, false, scope)? {
                    Bound::Group(g) => g,
                    _ => return None,
                };
                St::Protect {
                    group,
                    stop_loss: stop_loss.as_ref().map(|s| self.spec(s, true, scope)),
                    target: target.as_ref().map(|s| self.spec(s, true, scope)),
                    trail: trail.as_ref().map(|t| self.trail(t, true, scope)),
                    span: *span,
                }
            }
            Stmt::Resolve { selector, span } => match self.resolve(selector, scope) {
                Some(Symbol::Instrument(i))
                    if self
                        .instruments
                        .get(i)
                        .is_some_and(|d| !matches!(d.kind, InstrumentKind::Fixed { .. })) =>
                {
                    St::Resolve(i, *span)
                }
                Some(_) => {
                    self.error(
                        "not_a_selector",
                        format!("`{selector}` is not a future or option selector"),
                        *span,
                    );
                    return None;
                }
                None => {
                    self.unknown_name(selector, *span);
                    return None;
                }
            },
            Stmt::Set { var, value, span } => return self.set(var, value, *span, scope),
            Stmt::Notify { text, span } => St::Notify(self.notify(text, *span, scope), *span),
            Stmt::StopEntries { span } => St::StopEntries(*span),
            Stmt::StopStrategy { span } => St::StopStrategy(*span),
            Stmt::If {
                branches,
                otherwise,
                ..
            } => self.branches(branches, otherwise.as_deref(), scope),
            Stmt::For {
                var,
                set,
                body,
                span,
            } => return self.for_loop(var, set, body, *span, scope),
            Stmt::Count {
                var,
                from,
                to,
                body,
                span,
            } => return self.count_loop(var, from, to, body, *span, scope),
        })
    }

    /// Lowers `e` and checks it has type `ty` (a literal zero fits a percent).
    pub(crate) fn typed(&mut self, e: &Expr, ty: Ty, what: &str, scope: &Scope) -> crate::ir::Ex {
        let l = self.lower(e, scope);
        self.expect(&l, ty, what, e.span);
        l.ex
    }

    pub(crate) fn expect(&mut self, l: &Lowered, ty: Ty, what: &str, span: Span) -> bool {
        if ty.accepts(l.ty) || ty == Ty::Percent && l.is_zero() {
            return true;
        }
        let code = match (ty, l.ty) {
            (Ty::Percent, Ty::Number) | (Ty::Number, Ty::Percent) => "percent_vs_number",
            _ => "type_mismatch",
        };
        let hint = if code == "percent_vs_number" {
            "; write 2% for two percent"
        } else {
            ""
        };
        self.error(
            code,
            format!("{what} needs {}, found {}{hint}", ty.name(), l.ty.name()),
            span,
        );
        false
    }

    fn leg_ref(&mut self, e: &Expr, scope: &Scope) -> Option<LegRef> {
        match self.leg_arg(e, ParamKind::Leg, false, scope)? {
            Bound::Leg(l) => Some(l),
            _ => None,
        }
    }

    fn exit_target(&mut self, target: &ExitTarget, scope: &Scope) -> Option<ExitTargetIr> {
        let ExitTarget::Named { target } = target else {
            return Some(ExitTargetIr::All);
        };
        let name = match &target.kind {
            ExprKind::Name { name } => Some(name),
            ExprKind::Index { target, .. } => match &target.kind {
                ExprKind::Name { name } => Some(name),
                _ => None,
            },
            _ => None,
        };
        let is_leg = name.is_some_and(|n| match scope.lookup(n) {
            Some(Binding::Alias(symbol)) => matches!(symbol, Symbol::Leg(_) | Symbol::Group(_)),
            Some(_) => false,
            None => matches!(self.symbols.get(n), Some(Symbol::Leg(_) | Symbol::Group(_))),
        });
        if is_leg {
            return match self.leg_arg(target, ParamKind::LegOrGroup, false, scope)? {
                Bound::Leg(l) => Some(ExitTargetIr::Leg(l)),
                Bound::Group(g) => Some(ExitTargetIr::Group(g)),
                _ => None,
            };
        }
        let l = self.lower(target, scope);
        if !Ty::Instrument.accepts(l.ty) {
            self.error(
                "type_mismatch",
                format!(
                    "exit takes a leg, a group, an instrument or all; found {}",
                    l.ty.name()
                ),
                target.span,
            );
            return None;
        }
        Some(ExitTargetIr::Instrument(l.ex))
    }

    fn quantity(&mut self, q: &Quantity, scope: &Scope) -> (QuantityKind, crate::ir::Ex) {
        let l = self.lower(&q.amount, scope);
        match q.kind {
            QuantityKind::Percent => {
                if l.ty == Ty::Number && !l.is_zero() {
                    self.error(
                        "percent_vs_number",
                        "write the part to exit as a percent such as 50%, or add lots or units",
                        q.amount.span,
                    );
                } else if self.expect(&l, Ty::Percent, "the part to exit", q.amount.span)
                    && let Some(Value::Num(p)) = l.value()
                    && (*p <= 0.0 || *p > 1.0)
                {
                    self.error(
                        "out_of_range",
                        "the part to exit is above 0% and at most 100%",
                        q.amount.span,
                    );
                }
            }
            QuantityKind::Lots | QuantityKind::Units => {
                if self.expect(&l, Ty::Number, "the quantity", q.amount.span)
                    && let Some(Value::Num(n)) = l.value()
                    && *n <= 0.0
                {
                    self.error(
                        "size_not_positive",
                        "the quantity must be above zero",
                        q.amount.span,
                    );
                }
            }
        }
        (q.kind, l.ex)
    }

    fn set(&mut self, var: &str, value: &Expr, span: Span, scope: &Scope) -> Option<St> {
        let v = match self.resolve(var, scope) {
            Some(Symbol::Var(v)) => v,
            Some(other) => {
                self.error(
                    "not_a_var",
                    format!("`{var}` is {}; only a var can be set", other.kind()),
                    span,
                );
                return None;
            }
            None => {
                self.unknown_name(var, span);
                return None;
            }
        };
        let (ty, per) = self.vars.get(v).map(|d| (d.ty, d.per))?;
        if let Some(u) = per
            && !scope.binds(u)
        {
            let universe = self
                .universes
                .get(u)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            self.error("var_needs_member", format!("`{var}` is kept per member of {universe}; set it inside a loop over {universe} or a rule on its members"), span);
            return None;
        }
        let l = self.lower(value, scope);
        if ty != Ty::Any {
            self.expect(&l, ty, &format!("`{var}`"), value.span);
        }
        Some(St::Set(v, l.ex, span))
    }

    fn notify(&mut self, text: &str, span: Span, scope: &Scope) -> Vec<NotifyPart> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    literal.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    literal.push('}');
                }
                '{' => {
                    let mut inner = String::new();
                    let mut closed = false;
                    for c in chars.by_ref() {
                        if c == '}' {
                            closed = true;
                            break;
                        }
                        inner.push(c);
                    }
                    if !closed {
                        self.error(
                            "notify_placeholder",
                            "a `{` in the message is not closed; write {{ for a brace",
                            span,
                        );
                        break;
                    }
                    if !literal.is_empty() {
                        parts.push(NotifyPart::Text(std::mem::take(&mut literal)));
                    }
                    match parse_expr(&inner) {
                        Ok(expr) => {
                            let l = self.lower(&expr, scope);
                            if matches!(l.ty, Ty::Record | Ty::Members(_)) {
                                self.error(
                                    "notify_placeholder",
                                    format!("`{{{inner}}}` is not a single value"),
                                    span,
                                );
                            }
                            parts.push(NotifyPart::Value(l.ex));
                        }
                        Err(_) => self.error(
                            "notify_placeholder",
                            format!("`{{{inner}}}` is not an expression"),
                            span,
                        ),
                    }
                }
                '}' => self.error(
                    "notify_placeholder",
                    "a `}` in the message has no `{`; write }} for a brace",
                    span,
                ),
                c => literal.push(c),
            }
        }
        if !literal.is_empty() {
            parts.push(NotifyPart::Text(literal));
        }
        parts
    }

    fn branches(&mut self, branches: &[Branch], otherwise: Option<&[Stmt]>, scope: &Scope) -> St {
        let mut out = Vec::with_capacity(branches.len());
        for (i, branch) in branches.iter().enumerate() {
            self.push(format!("branches[{i}]"));
            let condition = self.typed(&branch.condition, Ty::Bool, "the condition", scope);
            let body = self.body(&branch.body, scope);
            self.pop();
            out.push((condition, body));
        }
        let otherwise = match otherwise {
            Some(stmts) => {
                self.push("otherwise");
                let body = self.body(stmts, scope);
                self.pop();
                body
            }
            None => Vec::new(),
        };
        St::If(out, otherwise)
    }

    fn for_loop(
        &mut self,
        var: &str,
        set: &Expr,
        body: &[Stmt],
        span: Span,
        scope: &Scope,
    ) -> Option<St> {
        self.loop_var_name(var, span, scope);
        let l = self.lower(set, scope);
        let universe = match l.ty {
            Ty::Members(u) => u,
            Ty::Any => return None,
            other => {
                self.error(
                    "not_a_set",
                    format!(
                        "for loops over a universe or a set such as top(5, u, by: x), found {}",
                        other.name()
                    ),
                    set.span,
                );
                return None;
            }
        };
        let slot = self.loop_slots;
        self.loop_slots += 1;
        let mut inner = scope.with_member(universe);
        inner
            .locals
            .push((var.to_owned(), Binding::Loop { slot, universe }));
        let body = self.body(body, &inner);
        Some(St::For {
            slot,
            universe,
            set: l.ex,
            body,
        })
    }

    /// A leg reference for an order's own leg, group or `after`.
    pub(crate) fn named_leg(&mut self, name: &str, span: Span, scope: &Scope) -> Option<LegRef> {
        match self.resolve(name, scope) {
            Some(Symbol::Leg(l)) => {
                let per = self.legs.get(l).and_then(|d| d.per);
                let member = self.member_sel(per, None, name, false, span, scope)?;
                Some(LegRef { leg: l, member })
            }
            Some(other) => {
                self.error(
                    "expects_leg",
                    format!("`{name}` is {}, not a leg", other.kind()),
                    span,
                );
                None
            }
            None => {
                self.unknown_leg(name, span);
                None
            }
        }
    }

    pub(crate) fn current_member(per: Option<usize>, scope: &Scope) -> MemberSel {
        match per {
            Some(u) if scope.binds(u) => MemberSel::Current,
            _ => MemberSel::None,
        }
    }
}

fn stmt_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Comment { .. } => Span::default(),
        Stmt::Order(order) => order.span,
        Stmt::Exit { span, .. }
        | Stmt::Cancel { span, .. }
        | Stmt::Modify { span, .. }
        | Stmt::Protect { span, .. }
        | Stmt::Resolve { span, .. }
        | Stmt::Set { span, .. }
        | Stmt::Notify { span, .. }
        | Stmt::StopEntries { span }
        | Stmt::StopStrategy { span }
        | Stmt::If { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Count { span, .. } => *span,
    }
}
