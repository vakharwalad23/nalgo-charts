//! Operators on values, shared by constant folding and the runtime so both agree exactly.

use crate::catalog::Func;
use crate::ir::{BinOp, UnOp, Value};

const DAY: i64 = 86_400;

/// Applies a unary operator; a missing operand gives `na`, except `not na`, which is false.
pub fn unary(op: UnOp, value: &Value) -> Value {
    match (op, value) {
        (UnOp::Neg, Value::Num(n)) => Value::Num(-n),
        (UnOp::Neg, Value::Duration(d)) => Value::Duration(-d),
        (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
        (UnOp::Not, _) => Value::Bool(false),
        (UnOp::Neg, _) => Value::Na,
    }
}

fn number(n: f64) -> Value {
    if n.is_finite() {
        Value::Num(n)
    } else {
        Value::Na
    }
}

fn time_of(seconds: i64) -> Value {
    let wrapped = seconds.rem_euclid(DAY);
    Value::Time(u32::try_from(wrapped).unwrap_or(0))
}

/// Applies a binary operator other than `in`, which needs the runtime's member tables and is
/// answered with `None`.
pub fn binary(op: BinOp, left: &Value, right: &Value) -> Option<Value> {
    use Value::{Bool, Date, Duration, Na, Num, Text, Time};
    let value = match op {
        BinOp::And => Bool(left.truthy() && right.truthy()),
        BinOp::Or => Bool(left.truthy() || right.truthy()),
        BinOp::Coalesce => {
            if left.is_na() {
                right.clone()
            } else {
                left.clone()
            }
        }
        #[cfg(feature = "strategy")]
        BinOp::In => return None,
        BinOp::Add => match (left, right) {
            (Num(a), Num(b)) => number(a + b),
            (Time(t), Duration(d)) | (Duration(d), Time(t)) => time_of(i64::from(*t) + d),
            (Duration(a), Duration(b)) => Duration(a.saturating_add(*b)),
            _ => Na,
        },
        BinOp::Sub => match (left, right) {
            (Num(a), Num(b)) => number(a - b),
            (Time(t), Duration(d)) => time_of(i64::from(*t) - d),
            (Time(a), Time(b)) => Duration(i64::from(*a) - i64::from(*b)),
            (Duration(a), Duration(b)) => Duration(a.saturating_sub(*b)),
            _ => Na,
        },
        BinOp::Mul => match (left, right) {
            (Num(a), Num(b)) => number(a * b),
            (Duration(d), Num(n)) | (Num(n), Duration(d)) => {
                let product = *d as f64 * n;
                if product.is_finite() {
                    Duration(product.round() as i64)
                } else {
                    Na
                }
            }
            _ => Na,
        },
        BinOp::Div => match (left, right) {
            (Num(_), Num(b)) | (Duration(_), Num(b)) if *b == 0.0 => Na,
            (Num(a), Num(b)) => number(a / b),
            (Duration(d), Num(n)) => {
                let quotient = *d as f64 / n;
                if quotient.is_finite() {
                    Duration(quotient.round() as i64)
                } else {
                    Na
                }
            }
            (Duration(_), Duration(0)) => Na,
            (Duration(a), Duration(b)) => number(*a as f64 / *b as f64),
            _ => Na,
        },
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ordering = match (left, right) {
                (Num(a), Num(b)) => a.partial_cmp(b),
                (Time(a), Time(b)) => Some(a.cmp(b)),
                (Duration(a), Duration(b)) => Some(a.cmp(b)),
                (Date(a), Date(b)) => Some(a.cmp(b)),
                (Bool(a), Bool(b)) => Some(a.cmp(b)),
                (Text(a), Text(b)) => Some(a.cmp(b)),
                #[cfg(feature = "strategy")]
                (Value::Inst(a), Value::Inst(b)) => Some(a.cmp(b)),
                _ => None,
            };
            let Some(ordering) = ordering else {
                return Some(Bool(false));
            };
            Bool(match op {
                BinOp::Eq => ordering.is_eq(),
                BinOp::Ne => ordering.is_ne(),
                BinOp::Lt => ordering.is_lt(),
                BinOp::Le => ordering.is_le(),
                BinOp::Gt => ordering.is_gt(),
                _ => ordering.is_ge(),
            })
        }
    };
    Some(value)
}

fn round_half_away(x: f64, digits: f64) -> Value {
    let scale = 10f64.powi(digits.clamp(-15.0, 15.0) as i32);
    number((x * scale).round() / scale)
}

/// Evaluates a pure math function; `None` when `func` is not one. Any missing argument gives
/// `na`, except for `is_na`.
pub fn math(func: Func, args: &[Value]) -> Option<Value> {
    if func == Func::IsNa {
        return Some(Value::Bool(args.first().is_none_or(Value::is_na)));
    }
    let nums: Option<Vec<f64>> = args.iter().map(Value::num).collect();
    let is_math = matches!(
        func,
        Func::Abs
            | Func::Min
            | Func::Max
            | Func::Round
            | Func::Floor
            | Func::Ceil
            | Func::Sqrt
            | Func::Log
            | Func::Log10
            | Func::Exp
            | Func::Pow
            | Func::Clamp
            | Func::Sign
    );
    if !is_math {
        return None;
    }
    let Some(n) = nums else {
        return Some(Value::Na);
    };
    let x = n.first().copied().unwrap_or(f64::NAN);
    let arg = |i: usize| n.get(i).copied().unwrap_or(f64::NAN);
    let value = match func {
        Func::Abs => number(x.abs()),
        Func::Min => number(n.iter().copied().fold(f64::INFINITY, f64::min)),
        Func::Max => number(n.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        Func::Round => round_half_away(x, if n.len() > 1 { arg(1) } else { 0.0 }),
        Func::Floor => number(x.floor()),
        Func::Ceil => number(x.ceil()),
        Func::Sqrt if x < 0.0 => Value::Na,
        Func::Sqrt => number(x.sqrt()),
        Func::Log | Func::Log10 if x <= 0.0 => Value::Na,
        Func::Log => number(x.ln()),
        Func::Log10 => number(x.log10()),
        Func::Exp => number(x.exp()),
        Func::Pow => number(x.powf(arg(1))),
        Func::Clamp if arg(1) > arg(2) => Value::Na,
        Func::Clamp => number(x.clamp(arg(1), arg(2))),
        Func::Sign => number(if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        }),
        _ => return None,
    };
    Some(value)
}

/// Bars back from a computed offset: a whole number from zero.
pub(crate) fn whole_back(n: f64) -> Option<usize> {
    (n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64).then_some(n as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(op: BinOp, l: Value, r: Value) -> Value {
        binary(op, &l, &r).unwrap()
    }

    #[test]
    fn na_propagates_and_compares_false() {
        assert_eq!(b(BinOp::Add, Value::Na, Value::Num(1.0)), Value::Na);
        assert_eq!(b(BinOp::Gt, Value::Na, Value::Num(1.0)), Value::Bool(false));
        assert_eq!(b(BinOp::Ne, Value::Na, Value::Num(1.0)), Value::Bool(false));
        assert_eq!(
            b(BinOp::And, Value::Na, Value::Bool(true)),
            Value::Bool(false)
        );
        assert_eq!(unary(UnOp::Not, &Value::Na), Value::Bool(false));
        assert_eq!(
            b(BinOp::Coalesce, Value::Na, Value::Num(2.0)),
            Value::Num(2.0)
        );
        assert_eq!(
            b(BinOp::Coalesce, Value::Num(1.0), Value::Num(2.0)),
            Value::Num(1.0)
        );
    }

    #[test]
    fn division_by_zero_is_na() {
        assert_eq!(b(BinOp::Div, Value::Num(1.0), Value::Num(0.0)), Value::Na);
        assert_eq!(
            b(BinOp::Div, Value::Duration(60), Value::Duration(0)),
            Value::Na
        );
        assert_eq!(
            b(BinOp::Div, Value::Duration(60), Value::Duration(30)),
            Value::Num(2.0)
        );
    }

    #[test]
    fn math_functions() {
        let m = |f, a: &[f64]| math(f, &a.iter().map(|x| Value::Num(*x)).collect::<Vec<_>>());
        assert_eq!(m(Func::Round, &[2.5]), Some(Value::Num(3.0)));
        assert_eq!(m(Func::Round, &[-2.5]), Some(Value::Num(-3.0)));
        assert_eq!(m(Func::Round, &[1.2345, 2.0]), Some(Value::Num(1.23)));
        assert_eq!(m(Func::Sqrt, &[-1.0]), Some(Value::Na));
        assert_eq!(m(Func::Log, &[0.0]), Some(Value::Na));
        assert_eq!(m(Func::Max, &[1.0, 3.0, 2.0]), Some(Value::Num(3.0)));
        assert_eq!(m(Func::Clamp, &[5.0, 1.0, 3.0]), Some(Value::Num(3.0)));
        assert_eq!(m(Func::Clamp, &[5.0, 3.0, 1.0]), Some(Value::Na));
        assert_eq!(
            math(Func::Max, &[Value::Num(1.0), Value::Na]),
            Some(Value::Na)
        );
        assert_eq!(math(Func::IsNa, &[Value::Na]), Some(Value::Bool(true)));
        assert_eq!(math(Func::Now, &[]), None);
    }

    #[test]
    fn time_arithmetic() {
        assert_eq!(
            b(BinOp::Add, Value::Time(33_300), Value::Duration(300)),
            Value::Time(33_600)
        );
        assert_eq!(
            b(BinOp::Sub, Value::Time(600), Value::Time(0)),
            Value::Duration(600)
        );
        assert_eq!(
            b(BinOp::Add, Value::Time(86_000), Value::Duration(800)),
            Value::Time(400)
        );
        assert_eq!(
            b(BinOp::Lt, Value::Time(1), Value::Time(2)),
            Value::Bool(true)
        );
    }
}
