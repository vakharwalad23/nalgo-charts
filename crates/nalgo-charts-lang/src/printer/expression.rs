//! Expressions with only the parentheses precedence needs, numbers and times.

use super::quote;
use crate::tree::{Expr, ExprKind, NEG_PRECEDENCE, NOT_PRECEDENCE, UnaryOp};

/// A number in its shortest exact form.
pub fn number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// An expression with only the parentheses precedence needs.
pub fn expr(e: &Expr) -> String {
    expr_at(e, 0)
}

// Binding strength of an expression as printed; literals, names and calls bind tightest
fn precedence_of(e: &Expr) -> u8 {
    match &e.kind {
        ExprKind::Number { value } if *value < 0.0 => NEG_PRECEDENCE,
        ExprKind::Unary {
            op: UnaryOp::Neg, ..
        } => NEG_PRECEDENCE,
        ExprKind::Unary {
            op: UnaryOp::Not, ..
        } => NOT_PRECEDENCE,
        ExprKind::Binary { op, .. } => op.precedence(),
        ExprKind::If { .. } => 0,
        _ => PRIMARY,
    }
}

const PRIMARY: u8 = 10;

// Prints `e`, in parentheses when it binds looser than `need`
fn expr_at(e: &Expr, need: u8) -> String {
    let text = match &e.kind {
        ExprKind::Number { value } => number(*value),
        ExprKind::Percent { value } => format!("{}%", number(*value)),
        ExprKind::Bool { value } => value.to_string(),
        ExprKind::Na => "na".to_owned(),
        ExprKind::Text { value } => quote(value),
        ExprKind::Time { seconds } => time_text(*seconds),
        ExprKind::Duration { duration } => {
            format!("{}{}", duration.value, duration.unit.suffix())
        }
        ExprKind::Date { date } => date.clone(),
        ExprKind::Weekday { day } => day.word().to_owned(),
        ExprKind::Color { value } => value.clone(),
        ExprKind::Name { name } => name.clone(),
        #[cfg(feature = "strategy")]
        ExprKind::Method { target, name, args } => {
            let parts: Vec<String> = args.iter().map(expr).collect();
            format!("{}.{name}({})", expr_at(target, PRIMARY), parts.join(", "))
        }
        ExprKind::Field { target, field } => format!("{}.{field}", expr_at(target, PRIMARY)),
        ExprKind::Index { target, offset } => {
            format!("{}[{}]", expr_at(target, PRIMARY), expr(offset))
        }
        ExprKind::Call { name, args, named } => {
            let mut parts: Vec<String> = args.iter().map(expr).collect();
            parts.extend(
                named
                    .iter()
                    .map(|arg| format!("{}: {}", arg.name, expr(&arg.value))),
            );
            format!("{name}({})", parts.join(", "))
        }
        ExprKind::Unary { op, operand } => match op {
            UnaryOp::Neg => format!("-{}", expr_at(operand, NEG_PRECEDENCE)),
            // A comparison after `not` keeps its parentheses so `not (a in b)` cannot be misread
            UnaryOp::Not => format!("not {}", expr_at(operand, PRIMARY)),
        },
        ExprKind::Binary { op, left, right } => {
            let precedence = op.precedence();
            // Comparisons do not chain, and a right operand of equal strength keeps its grouping
            let left_need = if op.is_comparison() {
                precedence + 1
            } else {
                precedence
            };
            format!(
                "{} {} {}",
                expr_at(left, left_need),
                op.symbol(),
                expr_at(right, precedence + 1)
            )
        }
        ExprKind::If {
            condition,
            then,
            otherwise,
        } => format!(
            "if {} then {} else {}",
            expr(condition),
            expr(then),
            expr(otherwise)
        ),
    };
    if precedence_of(e) < need {
        format!("({text})")
    } else {
        text
    }
}

/// `HH:MM` or `HH:MM:SS`.
pub fn time_text(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    if s == 0 {
        format!("{h:02}:{m:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}
