//! `ta.*` calls with a counterpart, and the mappings where conventions differ.

use super::ast::{Arg, E, Pos};
use super::calls::Args;
use super::scope::{Cx, Mapper, Miss, TResult, Tx, Ty, Val};

fn signature(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "ta.sma" | "ta.ema" | "ta.rma" | "ta.wma" | "ta.hma" | "ta.rsi" | "ta.mom" | "ta.roc"
        | "ta.cci" | "ta.mfi" | "ta.vwma" | "ta.change" | "ta.highest" | "ta.lowest"
        | "ta.highestbars" | "ta.lowestbars" | "ta.rising" | "ta.falling" | "ta.range"
        | "math.sum" => &["source", "length"],
        "ta.linreg" => &["source", "length", "offset"],
        "ta.cum" => &["source"],
        "ta.stdev" | "ta.variance" => &["source", "length", "biased"],
        "ta.correlation" => &["source1", "source2", "length"],
        "ta.valuewhen" => &["condition", "source", "occurrence"],
        "ta.barssince" => &["condition"],
        "ta.crossover" | "ta.crossunder" | "ta.cross" => &["source1", "source2"],
        "ta.macd" => &["source", "fastlen", "slowlen", "siglen"],
        "ta.stoch" => &["source", "high", "low", "length"],
        "ta.wpr" | "ta.atr" => &["length"],
        "ta.dmi" => &["diLength", "adxSmoothing"],
        "ta.tr" => &["handle_na"],
        "ta.supertrend" => &["factor", "atrPeriod"],
        "ta.sar" => &["start", "inc", "max"],
        "ta.bb" => &["series", "length", "mult"],
        "ta.kc" => &["series", "length", "mult", "useTrueRange"],
        "ta.pivothigh" | "ta.pivotlow" => &["source", "leftbars", "rightbars"],
        "ta.vwap" => &["source", "anchor", "stdev_mult"],
        _ => return None,
    })
}

/// A call of a language function on translated arguments.
pub(super) fn plain(name: &str, args: &[&Tx], ty: Ty) -> Tx {
    let parts: Vec<String> = args.iter().map(|a| a.text.clone()).collect();
    let mut t = Tx::from(format!("{name}({})", parts.join(", ")), ty, args);
    t.atom = true;
    t.constant = false;
    t
}

/// A field of a record value.
pub(super) fn member(t: &Tx, name: &str) -> Tx {
    let mut f = Tx::from(format!("{}.{name}", t.text), Ty::Num, &[t]);
    f.atom = true;
    f
}

impl Mapper {
    /// An input of an indicator: a series value, not one kept in a var.
    pub(super) fn series_arg(&self, t: Tx, name: &str, pos: Pos) -> TResult<Tx> {
        if t.pure {
            Ok(t)
        } else {
            Err(Miss::new(
                pos,
                name,
                format!("{name} over a value kept from bar to bar (a var) is not supported"),
            ))
        }
    }

    /// A length or other value fixed before the run.
    pub(super) fn fixed_arg(&mut self, t: Tx) -> Tx {
        if !t.constant {
            self.param_fixed = true;
        }
        t
    }

    pub(super) fn ta(&mut self, name: &str, args: &[Arg], pos: Pos, cx: &Cx) -> TResult<Val> {
        let Some(sig) = signature(name) else {
            return Err(Miss::new(pos, name, format!("`{name}` has no counterpart")));
        };
        let mut a = Args::bind(args, sig);
        // One-argument forms read the bar's high or low
        if matches!(
            name,
            "ta.highest" | "ta.lowest" | "ta.highestbars" | "ta.lowestbars"
        ) && a.positional == 1
            && args.iter().all(|x| x.name.is_none())
        {
            a.slots = vec![None, a.get(0)];
        }
        if matches!(name, "ta.pivothigh" | "ta.pivotlow") && a.positional == 2 {
            a.slots = vec![None, a.get(0), a.get(1)];
        }
        let one = |t: Tx| Ok(Val::One(t));
        let (src, n) = (0, 1);
        match name {
            "ta.sma" | "ta.ema" | "ta.rma" | "ta.wma" | "ta.hma" | "ta.rsi" | "ta.mom"
            | "ta.cum" | "ta.highest" | "ta.lowest" | "math.sum" => {
                let default = match name {
                    "ta.highest" => self.field("high", cx),
                    _ => self.field("low", cx),
                };
                let s = if matches!(name, "ta.highest" | "ta.lowest") {
                    self.arg_or(&a, src, default, cx)?
                } else {
                    self.arg(&a, src, name, pos, cx)?
                };
                let s = self.series_arg(s, name, pos)?;
                let nsl = match name {
                    "math.sum" => "sum",
                    other => other.trim_start_matches("ta."),
                };
                if name == "ta.cum" {
                    let ty = s.ty;
                    return one(plain(nsl, &[&s], ty));
                }
                let len = self.arg(&a, n, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let ty = if name == "ta.rsi" { Ty::Num } else { s.ty };
                one(plain(nsl, &[&s, &len], ty))
            }
            "ta.roc" => {
                let s = self.arg(&a, src, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(&a, n, name, pos, cx)?;
                let len = self.fixed_arg(len);
                // The language's roc is a fraction; Pine's is in percent points
                let r = plain("roc", &[&s, &len], Ty::Num);
                one(Tx::from(format!("{} * 100", r.text), Ty::Num, &[&r]))
            }
            "ta.cci" | "ta.mfi" => {
                let s = self.arg(&a, src, name, pos, cx)?;
                if s.field != Some("hlc3") {
                    return Err(Miss::new(
                        pos,
                        name,
                        format!("{name} is translated only over hlc3, the typical price it reads"),
                    ));
                }
                let len = self.arg(&a, n, name, pos, cx)?;
                let len = self.fixed_arg(len);
                one(self.series_call(name.trim_start_matches("ta."), &[&len], cx))
            }
            "ta.vwma" => {
                let s = self.arg(&a, src, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(&a, n, name, pos, cx)?;
                let len = self.fixed_arg(len);
                if s.field == Some("close") {
                    return one(self.series_call("vwma", &[&len], cx));
                }
                let v = self.field("volume", cx);
                let text = format!(
                    "sum({} * {}, {}) / sum({}, {})",
                    s.arg(),
                    v.text,
                    len.text,
                    v.text,
                    len.text
                );
                one(Tx::from(text, Ty::Num, &[&s, &len]))
            }
            "ta.linreg" => {
                let s = self.arg(&a, src, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(&a, n, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let offset = self.arg_or(&a, 2, Tx::num(0.0), cx)?;
                let offset = self.fixed_arg(offset);
                let line = plain("linreg", &[&s, &len], s.ty);
                if offset.literal() == Some(0.0) {
                    return one(line);
                }
                // The line read `offset` bars back is its value now less that many slopes
                let slope = plain("linreg_slope", &[&s, &len], Ty::Num);
                let text = format!("{} - {} * {}", line.text, offset.arg(), slope.text);
                one(Tx::from(text, s.ty, &[&line, &offset, &slope]))
            }
            "ta.change" => {
                let len = self.arg_or(&a, n, Tx::num(1.0), cx)?;
                let len = self.fixed_arg(len);
                let Some(e) = a.get(src) else {
                    return Err(Miss::new(pos, name, "ta.change needs a source"));
                };
                let s = self.one(e, cx)?;
                if s.pure {
                    if len.literal() == Some(1.0) {
                        return one(plain("change", &[&s], s.ty));
                    }
                    return one(plain("change", &[&s, &len], s.ty));
                }
                let back = self.back(&len, name, pos)?;
                let earlier = self.shifted(e, back, cx)?;
                let text = format!("{} - {}", s.arg(), earlier.arg());
                one(Tx::from(text, s.ty, &[&s, &earlier]))
            }
            _ => self.ta_more(name, &a, pos, cx),
        }
    }

    /// A count of bars back that must be a whole number written in the text.
    pub(super) fn back(&self, t: &Tx, name: &str, pos: Pos) -> TResult<usize> {
        match t.literal() {
            Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= 50.0 => Ok(n as usize),
            _ => Err(Miss::new(
                pos,
                name,
                "history of a value kept from bar to bar needs a whole number of bars up to 50",
            )),
        }
    }

    // The crossing of two values, compared with their values a bar ago when either is a var
    pub(super) fn crossing(&mut self, name: &str, a: &Args<'_>, pos: Pos, cx: &Cx) -> TResult<Tx> {
        let (Some(ea), Some(eb)) = (a.get(0), a.get(1)) else {
            return Err(Miss::new(pos, name, format!("{name} needs two sources")));
        };
        let x = self.one(ea, cx)?;
        let y = self.one(eb, cx)?;
        if x.pure && y.pure {
            let nsl = match name {
                "ta.crossover" => "crosses_above",
                "ta.crossunder" => "crosses_below",
                _ => "crosses",
            };
            return Ok(plain(nsl, &[&x, &y], Ty::Bool));
        }
        let x1 = self.shifted(ea, 1, cx)?;
        let y1 = self.shifted(eb, 1, cx)?;
        let over = format!("{} > {} and {} <= {}", x.arg(), y.arg(), x1.arg(), y1.arg());
        let under = format!("{} < {} and {} >= {}", x.arg(), y.arg(), x1.arg(), y1.arg());
        let text = match name {
            "ta.crossover" => over,
            "ta.crossunder" => under,
            _ => format!("({over}) or ({under})"),
        };
        Ok(Tx::from(text, Ty::Bool, &[&x, &y, &x1, &y1]))
    }

    /// The source of a call that reads the chart's bars, which must be the given field.
    pub(super) fn needs_field(
        &mut self,
        e: Option<&E>,
        field: &str,
        name: &str,
        pos: Pos,
        cx: &Cx,
    ) -> TResult<()> {
        let Some(e) = e else {
            return Ok(());
        };
        let t = self.one(e, cx)?;
        if t.field == Some(field) {
            Ok(())
        } else {
            Err(Miss::new(
                pos,
                name,
                format!("{name} is translated only with {field} as its source"),
            ))
        }
    }

    pub(super) fn record(&self, base: &Tx, fields: &[&str]) -> Val {
        Val::Many(fields.iter().map(|f| member(base, f)).collect())
    }
}
