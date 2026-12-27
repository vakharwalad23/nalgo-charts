//! Expressions: literals, operators, conditionals and constant arguments.

use super::decls::parse_date;
use super::{Compiler, Lowered, Scope, types};
use crate::diag::Span;
use crate::ir::{BinOp, Ex, Ty, UnOp, Value};
use crate::ops;
use crate::tree::{BinaryOp, Expr, ExprKind, UnaryOp};

pub(crate) const fn bin_op(op: BinaryOp) -> BinOp {
    match op {
        BinaryOp::Add => BinOp::Add,
        BinaryOp::Sub => BinOp::Sub,
        BinaryOp::Mul => BinOp::Mul,
        BinaryOp::Div => BinOp::Div,
        BinaryOp::Eq => BinOp::Eq,
        BinaryOp::Ne => BinOp::Ne,
        BinaryOp::Lt => BinOp::Lt,
        BinaryOp::Le => BinOp::Le,
        BinaryOp::Gt => BinOp::Gt,
        BinaryOp::Ge => BinOp::Ge,
        BinaryOp::And => BinOp::And,
        BinaryOp::Or => BinOp::Or,
        BinaryOp::Coalesce => BinOp::Coalesce,
        BinaryOp::In => BinOp::In,
    }
}

impl Compiler<'_> {
    /// Lowers an expression, recording every error; a failed part becomes [`Lowered::any`].
    pub(crate) fn lower(&mut self, e: &Expr, scope: &Scope) -> Lowered {
        if self.budget == 0 {
            return Lowered::any();
        }
        self.budget -= 1;
        if self.budget == 0 {
            self.error(
                "too_complex",
                "the strategy expands to too many expressions; simplify nested lets or functions",
                e.span,
            );
            return Lowered::any();
        }
        match &e.kind {
            ExprKind::Number { value } => Lowered::constant(Value::Num(*value), Ty::Number),
            ExprKind::Percent { value } => {
                Lowered::constant(Value::Num(*value / 100.0), Ty::Percent)
            }
            ExprKind::Bool { value } => Lowered::constant(Value::Bool(*value), Ty::Bool),
            ExprKind::Na => Lowered::any(),
            ExprKind::Text { value } => Lowered::constant(Value::Text(value.clone()), Ty::Text),
            ExprKind::Time { seconds } => {
                if *seconds >= 86_400 {
                    self.error("invalid_time", "a time of day is before 24:00", e.span);
                }
                Lowered::constant(Value::Time(*seconds % 86_400), Ty::Time)
            }
            ExprKind::Duration { duration } => {
                Lowered::constant(Value::Duration(duration.seconds()), Ty::Duration)
            }
            ExprKind::Date { date } => match parse_date(date) {
                Some(d) => Lowered::constant(Value::Date(d), Ty::Date),
                None => {
                    self.error(
                        "invalid_date",
                        format!("`{date}` is not a date (YYYY-MM-DD)"),
                        e.span,
                    );
                    Lowered::any()
                }
            },
            ExprKind::Weekday { day } => {
                Lowered::constant(Value::Num(f64::from(day.number())), Ty::Number)
            }
            ExprKind::Color { value } => self.color_value(value, e.span),
            ExprKind::Name { name } => self.name(name, e.span, scope),
            ExprKind::Method { target, name, args } => {
                self.method(target, name, args, e.span, scope)
            }
            ExprKind::Field { target, field } => self.field(target, field, e.span, scope),
            ExprKind::Index { target, offset } => self.index(target, offset, e.span, scope),
            ExprKind::Call { name, args, named } => self.call(name, args, named, e.span, scope),
            ExprKind::Unary { op, operand } => self.unary(*op, operand, e.span, scope),
            ExprKind::Binary { op, left, right } => {
                self.binary(bin_op(*op), left, right, e.span, scope)
            }
            ExprKind::If {
                condition,
                then,
                otherwise,
            } => self.conditional(condition, then, otherwise, e.span, scope),
        }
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

    /// A whole number fixed before the run, from `min` to `max`.
    pub(crate) fn const_count(
        &mut self,
        e: &Expr,
        what: &str,
        min: usize,
        max: usize,
    ) -> Option<usize> {
        let l = self.lower(e, &Scope::default());
        match (l.ty, l.value()) {
            (Ty::Any, _) => None,
            (Ty::Number, Some(Value::Num(n)))
                if n.fract() == 0.0 && *n >= min as f64 && *n <= max as f64 =>
            {
                Some(*n as usize)
            }
            (Ty::Number, Some(Value::Num(_))) => {
                self.error(
                    "out_of_range",
                    format!("{what} must be a whole number from {min} to {max}"),
                    e.span,
                );
                None
            }
            (Ty::Number, _) => {
                self.error(
                    "not_constant",
                    format!("{what} must be fixed before the run: a number or an input"),
                    e.span,
                );
                None
            }
            (ty, _) => {
                self.error(
                    "type_mismatch",
                    format!("{what} must be a number, found {}", ty.name()),
                    e.span,
                );
                None
            }
        }
    }

    fn unary(&mut self, op: UnaryOp, operand: &Expr, span: Span, scope: &Scope) -> Lowered {
        let inner = self.lower(operand, scope);
        let (op, ok) = match op {
            UnaryOp::Neg => (
                UnOp::Neg,
                matches!(inner.ty, Ty::Number | Ty::Percent | Ty::Duration | Ty::Any),
            ),
            UnaryOp::Not => (UnOp::Not, matches!(inner.ty, Ty::Bool | Ty::Any)),
        };
        if !ok {
            let wants = if op == UnOp::Neg {
                "a number, percent or duration"
            } else {
                "a bool"
            };
            self.error(
                "type_mismatch",
                format!("expected {wants}, found {}", inner.ty.name()),
                span,
            );
            return Lowered::any();
        }
        let ty = if op == UnOp::Not { Ty::Bool } else { inner.ty };
        if let Some(v) = inner.value() {
            return Lowered::constant(ops::unary(op, v), ty);
        }
        let mut out = Lowered::new(
            Ex::Unary(op, Box::new(inner.ex.clone())),
            ty,
            inner.clock.clone(),
        );
        out = out.with_history(&inner);
        out
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let l = self.lower(left, scope);
        let r = self.lower(right, scope);
        let ty = match types::binary(op, &l, &r) {
            Ok(ty) => ty,
            Err(m) => {
                self.error(m.code, m.message, span);
                return Lowered::any();
            }
        };
        if let (Some(a), Some(b)) = (l.value(), r.value())
            && let Some(v) = ops::binary(op, a, b)
        {
            return Lowered::constant(v, ty);
        }
        let mut clock = l.clock.clone();
        clock.merge(&r.clock);
        let ex = Ex::Binary(op, Box::new(l.ex.clone()), Box::new(r.ex.clone()));
        Lowered::new(ex, ty, clock)
            .with_history(&l)
            .with_history(&r)
    }

    fn conditional(
        &mut self,
        condition: &Expr,
        then: &Expr,
        otherwise: &Expr,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let c = self.lower(condition, scope);
        if !Ty::Bool.accepts(c.ty) {
            self.error(
                "type_mismatch",
                format!("the condition must be a bool, found {}", c.ty.name()),
                condition.span,
            );
        }
        let a = self.lower(then, scope);
        let b = self.lower(otherwise, scope);
        let Some(ty) = types::unify(&a, &b) else {
            let code = if matches!(
                (a.ty, b.ty),
                (Ty::Number, Ty::Percent) | (Ty::Percent, Ty::Number)
            ) {
                "percent_vs_number"
            } else {
                "type_mismatch"
            };
            self.error(
                code,
                format!(
                    "both branches must have the same type; found {} and {}",
                    a.ty.name(),
                    b.ty.name()
                ),
                span,
            );
            return Lowered::any();
        };
        if let Some(Value::Bool(flag)) = c.value() {
            let mut chosen = if *flag { a } else { b };
            chosen.ty = ty;
            return chosen;
        }
        let mut clock = c.clock.clone();
        clock.merge(&a.clock);
        clock.merge(&b.clock);
        let ex = Ex::If(
            Box::new(c.ex.clone()),
            Box::new(a.ex.clone()),
            Box::new(b.ex.clone()),
        );
        Lowered::new(ex, ty, clock)
            .with_history(&c)
            .with_history(&a)
            .with_history(&b)
    }
}
