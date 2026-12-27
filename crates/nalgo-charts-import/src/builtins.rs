//! Pine's built-in variables and its math, `na` and conversion functions.

use super::ast::Pos;
use super::expr::FIELDS;
use super::scope::{Cx, Mapper, Miss, TResult, Tx, Ty};

/// Pine functions of `math` that map one to one.
const MATH: [(&str, &str); 11] = [
    ("math.abs", "abs"),
    ("math.max", "max"),
    ("math.min", "min"),
    ("math.round", "round"),
    ("math.floor", "floor"),
    ("math.ceil", "ceil"),
    ("math.sqrt", "sqrt"),
    ("math.log", "log"),
    ("math.log10", "log10"),
    ("math.exp", "exp"),
    ("math.pow", "pow"),
];

impl Mapper {
    pub(super) fn builtin_name(&mut self, name: &str, pos: Pos, cx: &Cx) -> TResult<Tx> {
        if let Some(f) = FIELDS.iter().find(|f| **f == name) {
            return Ok(self.field(f, cx));
        }
        if let Some(c) = super::colors::named(name) {
            return Ok(c);
        }
        let chart_only = |what: &str| {
            if cx.htf.is_some() {
                Err(Miss::new(
                    pos,
                    what,
                    format!("`{what}` cannot be read at another timeframe here"),
                ))
            } else {
                Ok(())
            }
        };
        Ok(match name {
            "hlcc4" => {
                let (h, l, c) = (
                    self.field("high", cx),
                    self.field("low", cx),
                    self.field("close", cx),
                );
                Tx::from(
                    format!("({} + {} + 2 * {}) / 4", h.text, l.text, c.text),
                    Ty::Num,
                    &[&h],
                )
            }
            "bar_index" => {
                chart_only(name)?;
                Tx::atom(self.bar_index(), Ty::Num, false, false)
            }
            "ta.tr" => self.series_call("tr", &[], cx),
            "ta.obv" => self.series_call("obv", &[], cx),
            "ta.accdist" => self.series_call("ad", &[], cx),
            "ta.vwap" => {
                chart_only(name)?;
                self.series_call("vwap", &[], cx)
            }
            "math.pi" => Tx::num(std::f64::consts::PI),
            "math.e" => Tx::num(std::f64::consts::E),
            "barstate.isconfirmed" => Tx::atom("true", Ty::Bool, true, true),
            "dayofweek" => {
                chart_only(name)?;
                Tx {
                    pure: false,
                    constant: false,
                    ..Tx::from(
                        "if day_of_week() == 7 then 1 else day_of_week() + 1".into(),
                        Ty::Num,
                        &[],
                    )
                }
            }
            "dayofmonth" => Tx::atom("day_of_month()", Ty::Num, false, false),
            "month" => Tx::atom("month()", Ty::Num, false, false),
            _ => {
                if let Some(day) = weekday(name) {
                    return Ok(Tx::num(day));
                }
                return Err(unknown_name(name, pos));
            }
        })
    }

    /// `name(chart, args...)` or the same on the longer series being read.
    pub(super) fn series_call(&self, name: &str, args: &[&Tx], cx: &Cx) -> Tx {
        let series = cx.htf.as_ref().map_or("chart", |h| h.series.as_str());
        let mut text = format!("{name}({series}");
        for a in args {
            text.push_str(", ");
            text.push_str(&a.text);
        }
        text.push(')');
        let mut t = Tx::from(text, Ty::Num, args);
        t.atom = true;
        t.constant = false;
        t.pure = args.iter().all(|a| a.pure);
        t
    }

    /// `math.*`, `nz`, `na`, `fixnan` and the conversions; `None` when `name` is none of them.
    pub(super) fn math_call(&mut self, name: &str, args: &[Tx], pos: Pos) -> TResult<Option<Tx>> {
        let refs: Vec<&Tx> = args.iter().collect();
        let joined = |args: &[Tx]| {
            args.iter()
                .map(|a| a.text.clone())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if let Some((_, nsl)) = MATH.iter().find(|(p, _)| *p == name) {
            let mut t = Tx::from(format!("{nsl}({})", joined(args)), Ty::Num, &refs);
            t.atom = true;
            return Ok(Some(t));
        }
        let first = || {
            args.first()
                .cloned()
                .ok_or_else(|| Miss::new(pos, name, format!("`{name}` needs an argument")))
        };
        let t = match name {
            "math.sign" => {
                let mut t = Tx::from(format!("sign({})", joined(args)), Ty::Num, &refs);
                t.atom = true;
                t
            }
            "math.avg" => {
                let parts: Vec<String> = args.iter().map(Tx::arg).collect();
                Tx::from(
                    format!("({}) / {}", parts.join(" + "), args.len()),
                    Ty::Num,
                    &refs,
                )
            }
            "nz" => {
                let x = first()?;
                let fallback = args.get(1).cloned().unwrap_or_else(|| {
                    if x.ty == Ty::Bool {
                        Tx::atom("false", Ty::Bool, true, true)
                    } else {
                        Tx::num(0.0)
                    }
                });
                let mut t = Tx::from(
                    format!("{} ?? {}", x.arg(), fallback.arg()),
                    if x.ty == Ty::Na { fallback.ty } else { x.ty },
                    &[&x, &fallback],
                );
                t.alpha = x.alpha;
                t
            }
            "na" => {
                let x = first()?;
                let mut t = Tx::from(format!("is_na({})", x.text), Ty::Bool, &[&x]);
                t.atom = true;
                t
            }
            "fixnan" => {
                let x = first()?;
                let mut t = Tx::from(
                    format!("value_when(not is_na({0}), {0}, 0)", x.text),
                    x.ty,
                    &[&x],
                );
                t.atom = true;
                t
            }
            "float" => first()?,
            "int" => {
                let x = first()?;
                if let Some(n) = x.literal() {
                    return Ok(Some(Tx::num(n.trunc())));
                }
                Tx::from(
                    format!("if {0} < 0 then ceil({0}) else floor({0})", x.arg()),
                    Ty::Num,
                    &[&x],
                )
            }
            "bool" => {
                let x = first()?;
                Tx::from(format!("{} != 0", x.arg()), Ty::Bool, &[&x])
            }
            _ => return Ok(None),
        };
        Ok(Some(t))
    }
}

fn weekday(name: &str) -> Option<f64> {
    let days = [
        "sunday",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
    ];
    let day = name.strip_prefix("dayofweek.")?;
    days.iter()
        .position(|d| *d == day)
        .map(|i| f64::from(u8::try_from(i + 1).unwrap_or(0)))
}

fn unknown_name(name: &str, pos: Pos) -> Miss {
    let (what, message) = if name.starts_with("barstate.") {
        (
            name,
            "bar states other than barstate.isconfirmed are not supported".to_owned(),
        )
    } else if matches!(
        name,
        "time" | "time_close" | "timenow" | "last_bar_index" | "last_bar_time"
    ) || name.starts_with("time.")
    {
        (
            name,
            "clock times are not read by indicators here".to_owned(),
        )
    } else if name.starts_with("syminfo.") || name.starts_with("timeframe.") {
        (
            name,
            "symbol and timeframe properties are not available".to_owned(),
        )
    } else if name.starts_with("strategy.") {
        (
            name,
            "strategy() scripts are written in the strategy language".to_owned(),
        )
    } else {
        (name, format!("`{name}` has no counterpart"))
    };
    Miss::new(pos, what, message)
}
