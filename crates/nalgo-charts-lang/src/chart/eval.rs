//! Evaluates an indicator's expressions and rule bodies against the chart's bars.

use crate::ids::InstrumentId;
use nalgo_charts_time::Timestamp;

use super::State;
use crate::catalog::Func;
use crate::ir::{Arg, BinOp, Ex, St, Value};
use crate::ops;
use crate::store::Store;

/// The id the chart's own instrument has in the bar store.
pub(crate) const CHART_INST: InstrumentId = InstrumentId(0);

/// The moment being evaluated: the bar's close and its session.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub end: Timestamp,
    pub open: Timestamp,
    pub close: Timestamp,
    pub date: nalgo_charts_time::Date,
    /// The exchange's clock at the end, the open and the close, in seconds since midnight.
    pub clock: [u32; 3],
}

/// Evaluation over borrowed state, with loop variables bound.
pub(crate) struct Eval<'a> {
    pub store: &'a Store,
    pub vars: &'a [Value],
    pub at: Moment,
    pub slots: Vec<(usize, Value)>,
}

impl Eval<'_> {
    pub fn eval(&self, ex: &Ex) -> Value {
        match ex {
            Ex::Const(v) => v.clone(),
            Ex::Var(v) => self.vars.get(*v).cloned().unwrap_or(Value::Na),
            Ex::Field {
                series,
                field,
                back,
            } => self.store.field(*series, CHART_INST, *field, *back),
            Ex::FieldAt {
                series,
                field,
                back,
            } => match self.eval(back).num().and_then(ops::whole_back) {
                Some(back) => self.store.field(*series, CHART_INST, *field, back),
                None => Value::Na,
            },
            Ex::Node { node, output } => self.store.output(*node, None, *output),
            Ex::Call { func, args } => self.call(*func, args),
            Ex::Unary(op, e) => ops::unary(*op, &self.eval(e)),
            Ex::Binary(op, a, b) => self.binary(*op, a, b),
            Ex::If(c, a, b) => {
                if self.eval(c).truthy() {
                    self.eval(a)
                } else {
                    self.eval(b)
                }
            }
            #[cfg(feature = "strategy")]
            Ex::Instrument(_) => Value::Inst(CHART_INST),
            Ex::Loop(slot) => self
                .slots
                .iter()
                .rev()
                .find(|(s, _)| s == slot)
                .map_or(Value::Na, |(_, v)| v.clone()),
            #[cfg(feature = "strategy")]
            Ex::VarOf(..) | Ex::Members { .. } => Value::Na,
        }
    }

    fn binary(&self, op: BinOp, a: &Ex, b: &Ex) -> Value {
        let left = self.eval(a);
        match op {
            BinOp::And if !left.truthy() => return Value::Bool(false),
            BinOp::Or if left.truthy() => return Value::Bool(true),
            BinOp::Coalesce if !left.is_na() => return left,
            #[cfg(feature = "strategy")]
            BinOp::In => return Value::Bool(false),
            _ => {}
        }
        let right = self.eval(b);
        ops::binary(op, &left, &right).unwrap_or(Value::Na)
    }

    fn call(&self, func: Func, args: &[Arg]) -> Value {
        let values: Vec<Value> = args
            .iter()
            .map(|a| match a {
                Arg::Value(e) => self.eval(e),
                _ => Value::Na,
            })
            .collect();
        if let Some(v) = ops::math(func, &values) {
            return v;
        }
        let at = self.at;
        let [now, open, close] = at.clock;
        let minutes =
            |from: Timestamp, to: Timestamp| Value::Num(to.seconds_since(from) as f64 / 60.0);
        match func {
            Func::Now => Value::Time(now),
            Func::Today => Value::Date(at.date),
            Func::DayOfWeek => Value::Num(f64::from(at.date.weekday())),
            Func::DayOfMonth => Value::Num(f64::from(at.date.day())),
            Func::Month => Value::Num(f64::from(at.date.month())),
            Func::Open => Value::Time(open),
            Func::Close => Value::Time(close),
            Func::MinutesSinceOpen => minutes(at.open, at.end),
            Func::MinutesToClose => minutes(at.end, at.close),
            _ => Value::Na,
        }
    }
}

/// Runs a rule body, writing vars into the state.
pub(crate) fn exec(state: &mut State, at: Moment, body: &[St], slots: &[(usize, Value)]) {
    for st in body {
        match st {
            St::Set(v, e, _) => {
                let value = Eval {
                    store: &state.store,
                    vars: &state.vars,
                    at,
                    slots: slots.to_vec(),
                }
                .eval(e);
                if let Some(slot) = state.vars.get_mut(*v) {
                    *slot = if value.is_na() { Value::Na } else { value };
                }
            }
            St::If(branches, otherwise) => {
                let mut taken = false;
                for (cond, inner) in branches {
                    let holds = Eval {
                        store: &state.store,
                        vars: &state.vars,
                        at,
                        slots: slots.to_vec(),
                    }
                    .eval(cond)
                    .truthy();
                    if holds {
                        exec(state, at, inner, slots);
                        taken = true;
                        break;
                    }
                }
                if !taken {
                    exec(state, at, otherwise, slots);
                }
            }
            St::Count {
                slot,
                from,
                to,
                body: inner,
            } => {
                let step = if to >= from { 1 } else { -1 };
                let mut i = *from;
                let mut bound = slots.to_vec();
                bound.push((*slot, Value::Na));
                loop {
                    if let Some(last) = bound.last_mut() {
                        last.1 = Value::Num(i as f64);
                    }
                    exec(state, at, inner, &bound);
                    if i == *to {
                        break;
                    }
                    i += step;
                }
            }
            #[cfg(feature = "strategy")]
            _ => {}
        }
    }
}
