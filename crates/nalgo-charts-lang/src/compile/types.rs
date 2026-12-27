//! Type and unit rules of the operators.

use super::Lowered;
use crate::ir::{BinOp, Ty};

/// Why an operator does not apply.
pub(crate) struct Mismatch {
    pub code: &'static str,
    pub message: String,
}

fn mismatch(op: BinOp, l: Ty, r: Ty) -> Mismatch {
    let wants = match op {
        BinOp::Add | BinOp::Sub => {
            "two numbers, two percents, a time and a duration, or two durations"
        }
        BinOp::Mul | BinOp::Div => "numbers, percents or a duration and a number",
        BinOp::And | BinOp::Or => "two bools",
        #[cfg(feature = "strategy")]
        BinOp::In => "an instrument and a set of universe members",
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            "two values of the same kind: numbers, percents, times, durations or dates"
        }
        BinOp::Eq | BinOp::Ne | BinOp::Coalesce => "two values of the same type",
    };
    Mismatch {
        code: "type_mismatch",
        message: format!(
            "`{}` needs {wants}; found {} and {}",
            symbol(op),
            l.name(),
            r.name()
        ),
    }
}

fn percent_vs_number(op: BinOp) -> Mismatch {
    Mismatch {
        code: "percent_vs_number",
        message: format!(
            "`{}` mixes a percent and a number: write 2% for two percent, or turn the percent into \
             a number by multiplying (price * 2%)",
            symbol(op)
        ),
    }
}

pub(crate) const fn symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "and",
        BinOp::Or => "or",
        BinOp::Coalesce => "??",
        #[cfg(feature = "strategy")]
        BinOp::In => "in",
    }
}

/// The common type of two values that must agree; a literal zero fits a percent.
pub(crate) fn unify(l: &Lowered, r: &Lowered) -> Option<Ty> {
    match (l.ty, r.ty) {
        (Ty::Any, t) | (t, Ty::Any) => Some(t),
        (a, b) if a == b => Some(a),
        (Ty::Percent, Ty::Number) if r.is_zero() => Some(Ty::Percent),
        (Ty::Number, Ty::Percent) if l.is_zero() => Some(Ty::Percent),
        _ => None,
    }
}

fn is_numeric(ty: Ty) -> bool {
    matches!(ty, Ty::Number | Ty::Percent | Ty::Any)
}

fn units_clash(l: Ty, r: Ty) -> bool {
    matches!(
        (l, r),
        (Ty::Number, Ty::Percent) | (Ty::Percent, Ty::Number)
    )
}

/// The result type of `l op r`.
pub(crate) fn binary(op: BinOp, l: &Lowered, r: &Lowered) -> Result<Ty, Mismatch> {
    use Ty::{Any, Bool, Date, Duration, Number, Percent, Time};
    let (a, b) = (l.ty, r.ty);
    let ty = match op {
        BinOp::Add | BinOp::Sub => match (a, b) {
            (Time, Duration) => Time,
            (Duration, Time) if op == BinOp::Add => Time,
            (Time, Time) if op == BinOp::Sub => Duration,
            (Duration, Duration) => Duration,
            (Time | Duration, Any) | (Any, Time | Duration) => Any,
            _ if is_numeric(a) && is_numeric(b) => match unify(l, r) {
                Some(t) => t,
                None => return Err(percent_vs_number(op)),
            },
            _ => return Err(mismatch(op, a, b)),
        },
        BinOp::Mul => match (a, b) {
            (Number, Number) | (Number, Percent) | (Percent, Number) => Number,
            (Percent, Percent) => Percent,
            (Duration, Number) | (Number, Duration) => Duration,
            (Any, _) | (_, Any) if is_numeric(a) && is_numeric(b) => Any,
            (Any, Duration) | (Duration, Any) => Duration,
            _ => return Err(mismatch(op, a, b)),
        },
        BinOp::Div => match (a, b) {
            (Number, Number) | (Percent, Percent) | (Number, Percent) => Number,
            (Percent, Number) => Percent,
            (Duration, Number) => Duration,
            (Duration, Duration) => Number,
            (Any, _) | (_, Any) if is_numeric(a) && is_numeric(b) => Any,
            (Duration, Any) | (Any, Duration) => Any,
            _ => return Err(mismatch(op, a, b)),
        },
        BinOp::Eq | BinOp::Ne => match unify(l, r) {
            Some(_) => Bool,
            None if units_clash(a, b) => return Err(percent_vs_number(op)),
            None => return Err(mismatch(op, a, b)),
        },
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => match unify(l, r) {
            Some(Number | Percent | Time | Duration | Date | Any) => Bool,
            Some(_) => return Err(mismatch(op, a, b)),
            None if units_clash(a, b) => return Err(percent_vs_number(op)),
            None => return Err(mismatch(op, a, b)),
        },
        BinOp::And | BinOp::Or => match (a, b) {
            (Bool | Any, Bool | Any) => Bool,
            _ => return Err(mismatch(op, a, b)),
        },
        BinOp::Coalesce => match unify(l, r) {
            Some(t) if !t.is_single() => return Err(mismatch(op, a, b)),
            Some(t) => t,
            None if units_clash(a, b) => return Err(percent_vs_number(op)),
            None => return Err(mismatch(op, a, b)),
        },
        #[cfg(feature = "strategy")]
        BinOp::In => match (a, b) {
            (Ty::Instrument | Any, Ty::Members(_) | Any) => Bool,
            _ => return Err(mismatch(op, a, b)),
        },
    };
    Ok(ty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::Clock;
    use crate::ir::{Ex, Value};

    fn v(ty: Ty) -> Lowered {
        Lowered::new(Ex::Var(0), ty, Clock::default())
    }

    fn zero() -> Lowered {
        Lowered::constant(Value::Num(0.0), Ty::Number)
    }

    #[test]
    fn unit_rules() {
        use Ty::*;
        let ok = |op, a, b| binary(op, &v(a), &v(b)).ok();
        assert_eq!(ok(BinOp::Add, Number, Number), Some(Number));
        assert_eq!(ok(BinOp::Add, Percent, Percent), Some(Percent));
        assert!(ok(BinOp::Add, Percent, Number).is_none());
        assert_eq!(ok(BinOp::Mul, Number, Percent), Some(Number));
        assert_eq!(ok(BinOp::Div, Percent, Number), Some(Percent));
        assert_eq!(ok(BinOp::Div, Number, Number), Some(Number));
        assert_eq!(ok(BinOp::Add, Time, Duration), Some(Time));
        assert_eq!(ok(BinOp::Sub, Time, Time), Some(Duration));
        assert!(ok(BinOp::Add, Time, Time).is_none());
        assert_eq!(ok(BinOp::Gt, Time, Time), Some(Bool));
        assert!(ok(BinOp::Gt, Bool, Bool).is_none());
        assert_eq!(ok(BinOp::Eq, Bool, Bool), Some(Bool));
        assert!(ok(BinOp::And, Number, Bool).is_none());
        #[cfg(feature = "strategy")]
        assert_eq!(ok(BinOp::In, Instrument, Members(0)), Some(Bool));
        let err = binary(BinOp::Gt, &v(Percent), &v(Number)).err().unwrap();
        assert_eq!(err.code, "percent_vs_number");
        assert_eq!(binary(BinOp::Gt, &v(Percent), &zero()).ok(), Some(Bool));
    }
}
