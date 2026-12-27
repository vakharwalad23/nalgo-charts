//! Counted loops: their bounds, their variable, and history reads with computed offsets.

use super::{Binding, Compiler, Lowered, Scope};
use crate::diag::Span;
use crate::ir::{BarField, Ex, St, Ty, Value};
use crate::tree::{Expr, ExprKind, Stmt};

impl Compiler<'_> {
    pub(crate) fn loop_var_name(&mut self, var: &str, span: Span, scope: &Scope) {
        if !super::decls::valid_name(var) {
            self.error(
                "invalid_name",
                format!("`{var}` cannot name a loop variable"),
                span,
            );
        } else if self.symbols.contains_key(var) || scope.lookup(var).is_some() {
            self.error(
                "duplicate_name",
                format!("`{var}` is already a name; pick another loop variable"),
                span,
            );
        }
    }

    fn loop_end(&mut self, e: &Expr) -> Option<i64> {
        let l = self.lower(e, &Scope::default());
        match (l.ty, l.value()) {
            (Ty::Any, _) => None,
            (Ty::Number, Some(Value::Num(n))) if n.fract() == 0.0 && n.abs() <= 1e9 => {
                Some(*n as i64)
            }
            (Ty::Number, Some(_)) => {
                self.error("out_of_range", "a loop counts whole numbers", e.span);
                None
            }
            _ => {
                self.error(
                    "loop_bound_unknown",
                    "a counted loop runs between whole numbers fixed before the run: numbers and inputs",
                    e.span,
                );
                None
            }
        }
    }

    pub(crate) fn count_loop(
        &mut self,
        var: &str,
        from: &Expr,
        to: &Expr,
        body: &[Stmt],
        span: Span,
        scope: &Scope,
    ) -> Option<St> {
        self.loop_var_name(var, span, scope);
        let first = self.loop_end(from);
        let last = self.loop_end(to);
        let (first, last) = (first?, last?);
        let passes = first.abs_diff(last).saturating_add(1);
        if usize::try_from(passes).map_or(true, |p| p > self.limits.loop_iterations) {
            self.error(
                "loop_too_long",
                format!(
                    "the loop runs {passes} times; at most {} are allowed",
                    self.limits.loop_iterations
                ),
                span,
            );
            return None;
        }
        let slot = self.loop_slots;
        self.loop_slots += 1;
        let mut inner = scope.clone();
        inner
            .locals
            .push((var.to_owned(), Binding::Counter { slot }));
        self.loop_ranges.push((slot, first, last));
        let body = self.body(body, &inner);
        self.loop_ranges.pop();
        Some(St::Count {
            slot,
            from: first,
            to: last,
            body,
        })
    }
}

impl Compiler<'_> {
    /// `x[i]` with an offset computed from counted loop variables: the bounds of the offset come
    /// from the loop ranges, so the series keeps enough bars. `None` when the offset is fixed.
    pub(crate) fn counted_index(
        &mut self,
        target: &Expr,
        offset: &Expr,
        span: Span,
        scope: &Scope,
    ) -> Option<Lowered> {
        if !mentions_counter(offset, scope) {
            return None;
        }
        let back = self.lower(offset, scope);
        if !Ty::Number.accepts(back.ty) {
            self.error(
                "type_mismatch",
                format!("the bars back must be a number, found {}", back.ty.name()),
                offset.span,
            );
            return Some(Lowered::any());
        }
        let Some((low, high)) = self.range_of(&back.ex) else {
            self.error(
                "loop_bound_unknown",
                "inside a counted loop, the bars back are the loop variable plus or minus numbers and inputs, such as x[i] or x[i + 1]",
                offset.span,
            );
            return Some(Lowered::any());
        };
        let high = high.max(0);
        if low < 0 || usize::try_from(high).map_or(true, |h| h > self.limits.history) {
            self.error(
                "out_of_range",
                format!(
                    "the bars back run from {low} to {high}; they must stay from 0 to {}",
                    self.limits.history
                ),
                offset.span,
            );
            return Some(Lowered::any());
        }
        let base = self.lower(target, scope);
        let Ex::Field {
            series,
            field,
            back: 0,
        } = base.ex
        else {
            if base.ty != Ty::Any {
                self.error(
                    "needs_field",
                    "inside a counted loop, history with the loop variable reads a bar field, such as chart.close[i]",
                    span,
                );
            }
            return Some(Lowered::any());
        };
        let high = usize::try_from(high).unwrap_or(0);
        let name = crate::catalog::BAR_FIELDS
            .iter()
            .find(|(f, _)| BarField::parse(f) == Some(field))
            .map_or("close", |(f, _)| *f);
        // Reading the field at its deepest offset keeps that many bars and sets the warm-up
        let deepest = self.series_field(series, name, high, span, scope);
        let mut out = Lowered::new(
            Ex::FieldAt {
                series,
                field,
                back: Box::new(back.ex),
            },
            deepest.ty,
            deepest.clock.clone(),
        );
        out.clock.dynamic = true;
        out.ready = deepest.ready;
        out.settle = deepest.settle;
        Some(out)
    }

    /// The lowest and highest value an offset takes over the counted loops it reads.
    pub(crate) fn range_of(&self, ex: &Ex) -> Option<(i64, i64)> {
        match ex {
            Ex::Const(Value::Num(n)) if n.fract() == 0.0 => Some((*n as i64, *n as i64)),
            Ex::Loop(slot) => self
                .loop_ranges
                .iter()
                .rev()
                .find(|(s, _, _)| s == slot)
                .map(|(_, a, b)| (*a.min(b), *a.max(b))),
            Ex::Unary(crate::ir::UnOp::Neg, a) => self.range_of(a).map(|(l, h)| (-h, -l)),
            Ex::Binary(op, a, b) => {
                let (al, ah) = self.range_of(a)?;
                let (bl, bh) = self.range_of(b)?;
                match op {
                    crate::ir::BinOp::Add => Some((al + bl, ah + bh)),
                    crate::ir::BinOp::Sub => Some((al - bh, ah - bl)),
                    crate::ir::BinOp::Mul => {
                        let products = [al * bl, al * bh, ah * bl, ah * bh];
                        Some((
                            products.iter().copied().min()?,
                            products.iter().copied().max()?,
                        ))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

// Whether an expression reads a counted loop's variable
fn mentions_counter(e: &Expr, scope: &Scope) -> bool {
    match &e.kind {
        ExprKind::Name { name } => matches!(scope.lookup(name), Some(Binding::Counter { .. })),
        ExprKind::Unary { operand, .. } => mentions_counter(operand, scope),
        ExprKind::Binary { left, right, .. } => {
            mentions_counter(left, scope) || mentions_counter(right, scope)
        }
        ExprKind::If {
            condition,
            then,
            otherwise,
        } => {
            mentions_counter(condition, scope)
                || mentions_counter(then, scope)
                || mentions_counter(otherwise, scope)
        }
        ExprKind::Call { args, named, .. } => {
            args.iter().any(|a| mentions_counter(a, scope))
                || named.iter().any(|a| mentions_counter(&a.value, scope))
        }
        _ => false,
    }
}
