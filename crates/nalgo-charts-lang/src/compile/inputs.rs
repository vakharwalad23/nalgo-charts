//! Inputs: defaults, bounds, choices, and the values a run overrides them with.

use serde_json::Value as Json;

use super::{Compiler, InputValues, Lowered, Scope};
use crate::diag::Span;
use crate::ir::{InputDef, InputSpec, Ty, Value};
use crate::parser::parse_expr;
use crate::printer::time_text;
use crate::tree::{Expr, Input, Item};

impl Compiler<'_> {
    pub(crate) fn declare_inputs(&mut self, overrides: &InputValues) {
        let tree = self.tree;
        let items = &tree.items;
        for (index, item) in items.iter().enumerate() {
            if let Item::Input(input) = item {
                self.push(format!("items[{index}]"));
                self.input(input, overrides.get(&input.name));
                self.pop();
            }
        }
        for name in overrides.keys() {
            if !self.inputs.iter().any(|i| &i.name == name) {
                self.error(
                    "unknown_input",
                    format!("there is no input named `{name}`"),
                    Span::default(),
                );
            }
        }
    }

    fn input(&mut self, input: &Input, given: Option<&Json>) {
        let (mut value, ty) = self.input_literal(&input.default, "default");
        let default_value = value.clone();
        let ty = match ty {
            Ty::Number | Ty::Percent | Ty::Bool | Ty::Time | Ty::Duration | Ty::Date | Ty::Text => {
                ty
            }
            Ty::Color if self.is_indicator() => ty,
            Ty::Any => Ty::Any,
            other => {
                self.error(
                    "input_type",
                    format!("an input holds a number, percent, bool, time, duration, date, text or (in an indicator) color, not {}", other.name()),
                    input.default.span,
                );
                Ty::Any
            }
        };
        let ordered = matches!(
            ty,
            Ty::Number | Ty::Percent | Ty::Time | Ty::Duration | Ty::Date
        );
        let mut bounds: [Option<Value>; 2] = [None, None];
        let mut step_value = None;
        for (slot, (bound, word)) in [(&input.min, "min"), (&input.max, "max")]
            .into_iter()
            .enumerate()
        {
            let Some(expr) = bound else { continue };
            if !ordered {
                self.error(
                    "input_bound",
                    format!("`{word}` needs a number, percent, time, duration or date input"),
                    expr.span,
                );
                continue;
            }
            let (b, bty) = self.input_literal(expr, word);
            if bty == ty {
                bounds[slot] = Some(b);
            } else if bty != Ty::Any {
                self.error(
                    "type_mismatch",
                    format!(
                        "`{word}` must be {} like the default, not {}",
                        ty.name(),
                        bty.name()
                    ),
                    expr.span,
                );
            }
        }
        if let Some(expr) = &input.step {
            let (step, sty) = self.input_literal(expr, "step");
            let positive = match &step {
                Value::Num(n) => *n > 0.0,
                Value::Duration(d) => *d > 0,
                _ => false,
            };
            if !matches!(ty, Ty::Number | Ty::Percent | Ty::Duration) || sty != ty || !positive {
                self.error(
                    "input_bound",
                    "`step` must be a positive value of the input's type",
                    expr.span,
                );
            } else {
                step_value = Some(step);
            }
        }
        if !input.choices.is_empty() {
            if ty != Ty::Text {
                self.error("input_bound", "`choices` needs a text input", input.span);
            } else if !matches!(&value, Value::Text(t) if input.choices.contains(t)) {
                self.error(
                    "input_not_a_choice",
                    "the default must be one of the choices",
                    input.default.span,
                );
            }
        }
        if let (Some(min), Some(max)) = (&bounds[0], &bounds[1])
            && crate::ops::binary(crate::ir::BinOp::Gt, min, max) == Some(Value::Bool(true))
        {
            self.error("input_bound", "`min` is above `max`", input.span);
        }
        if !self.within(&value, &bounds) {
            self.error(
                "input_out_of_range",
                format!("the default of `{}` is outside its bounds", input.name),
                input.default.span,
            );
        }
        if let Some(given) = given {
            match self.override_value(given, ty) {
                Some(v) if !self.within(&v, &bounds) => self.error(
                    "input_out_of_range",
                    format!(
                        "`{}` = {} is outside its bounds",
                        input.name,
                        json_of(&v, ty)
                    ),
                    Span::default(),
                ),
                Some(Value::Text(t))
                    if !input.choices.is_empty() && !input.choices.contains(&t) =>
                {
                    self.error(
                        "input_not_a_choice",
                        format!(
                            "`{}` must be one of: {}",
                            input.name,
                            input.choices.join(", ")
                        ),
                        Span::default(),
                    );
                }
                Some(v) => value = v,
                None => self.error(
                    "input_type",
                    format!("`{}` needs {}", input.name, override_hint(ty)),
                    Span::default(),
                ),
            }
        }
        self.input_specs.push(InputSpec {
            name: input.name.clone(),
            ty: type_word(ty).to_owned(),
            default: json_of(&default_value, ty),
            min: bounds[0].as_ref().map(|b| json_of(b, ty)),
            max: bounds[1].as_ref().map(|b| json_of(b, ty)),
            step: step_value.as_ref().map(|b| json_of(b, ty)),
            choices: input.choices.clone(),
        });
        self.inputs.push(InputDef {
            name: input.name.clone(),
            ty: type_word(ty),
            value: json_of(&value, ty),
        });
        self.input_values.push((value, ty));
    }

    fn input_literal(&mut self, expr: &Expr, what: &str) -> (Value, Ty) {
        let lowered = self.lower(expr, &Scope::default());
        match lowered.value() {
            Some(Value::Na) if lowered.ty == Ty::Any => (Value::Na, Ty::Any),
            Some(v) => (v.clone(), lowered.ty),
            None => {
                self.error(
                    "not_constant",
                    format!("the {what} of an input must be a fixed value"),
                    expr.span,
                );
                (Value::Na, Ty::Any)
            }
        }
    }

    fn within(&self, value: &Value, bounds: &[Option<Value>; 2]) -> bool {
        let gt = |a: &Value, b: &Value| {
            crate::ops::binary(crate::ir::BinOp::Gt, a, b) == Some(Value::Bool(true))
        };
        let below = bounds[0].as_ref().is_some_and(|min| gt(min, value));
        let above = bounds[1].as_ref().is_some_and(|max| gt(value, max));
        !below && !above
    }

    fn override_value(&mut self, given: &Json, ty: Ty) -> Option<Value> {
        match (ty, given) {
            (Ty::Number, Json::Number(n)) => n.as_f64().filter(|f| f.is_finite()).map(Value::Num),
            (Ty::Percent, Json::Number(n)) => n
                .as_f64()
                .filter(|f| f.is_finite())
                .map(|f| Value::Num(f / 100.0)),
            (Ty::Bool, Json::Bool(b)) => Some(Value::Bool(*b)),
            (Ty::Text, Json::String(s)) => Some(Value::Text(s.clone())),
            (Ty::Color, Json::String(s)) => super::chart::parse_color(s).map(Value::Color),
            (Ty::Any, _) => None,
            (_, Json::String(s)) => {
                let expr = parse_expr(s).ok()?;
                let lowered: Lowered = self.lower(&expr, &Scope::default());
                (lowered.ty == ty)
                    .then(|| lowered.value().cloned())
                    .flatten()
            }
            _ => None,
        }
    }
}

const fn type_word(ty: Ty) -> &'static str {
    match ty {
        Ty::Percent => "percent",
        Ty::Bool => "bool",
        Ty::Time => "time",
        Ty::Duration => "duration",
        Ty::Date => "date",
        Ty::Text => "text",
        Ty::Color => "color",
        _ => "number",
    }
}

const fn override_hint(ty: Ty) -> &'static str {
    match ty {
        Ty::Percent => "a number in percent (30 for 30%) or a text such as \"30%\"",
        Ty::Bool => "true or false",
        Ty::Time => "a time such as \"09:20\"",
        Ty::Duration => "a duration such as \"5m\"",
        Ty::Date => "a date such as \"2026-10-27\"",
        Ty::Text => "a text",
        Ty::Color => "a color such as \"#3b82c4\"",
        _ => "a number",
    }
}

/// An input value in JSON: percents in percent units, times, durations and dates as text.
pub(crate) fn json_of(value: &Value, ty: Ty) -> Json {
    match value {
        Value::Num(n) if ty == Ty::Percent => serde_json::json!(round12(n * 100.0)),
        Value::Num(n) => serde_json::json!(n),
        Value::Bool(b) => Json::Bool(*b),
        Value::Time(t) => Json::String(time_text(*t)),
        Value::Duration(d) => Json::String(duration_text(*d)),
        Value::Date(d) => Json::String(d.to_string()),
        Value::Text(t) => Json::String(t.clone()),
        Value::Color(c) => Json::String(super::chart::color_text(*c)),
        Value::Na => Json::Null,
        #[cfg(feature = "strategy")]
        Value::Inst(_) | Value::Members(_) => Json::Null,
    }
}

fn round12(x: f64) -> f64 {
    (x * 1e12).round() / 1e12
}

/// A duration in the largest unit that divides it.
pub(crate) fn duration_text(seconds: i64) -> String {
    for (unit, size) in [("d", 86_400), ("h", 3_600), ("m", 60)] {
        if seconds != 0 && seconds % size == 0 {
            return format!("{}{unit}", seconds / size);
        }
    }
    format!("{seconds}s")
}
