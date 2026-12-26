//! The `ta.*` calls that read the chart's bars, return tuples or need an expansion.

use super::ast::Pos;
use super::calls::Args;
use super::scope::{Cx, Mapper, Miss, TResult, Tx, Ty, Val};
use super::ta::{member, plain};

impl Mapper {
    pub(super) fn ta_more(&mut self, name: &str, a: &Args<'_>, pos: Pos, cx: &Cx) -> TResult<Val> {
        let one = |t: Tx| Ok(Val::One(t));
        match name {
            "ta.crossover" | "ta.crossunder" | "ta.cross" => one(self.crossing(name, a, pos, cx)?),
            "ta.rising" | "ta.falling" => {
                // Rising over n bars means each of the last n bars is above the one before it
                let s = self.arg(a, 0, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(a, 1, name, pos, cx)?;
                let len = self.fixed_arg(len);
                one(plain(name.trim_start_matches("ta."), &[&s, &len], Ty::Bool))
            }
            "ta.highestbars" | "ta.lowestbars" => {
                let (field, line) = if name == "ta.highestbars" {
                    ("high", "up")
                } else {
                    ("low", "down")
                };
                self.needs_field(a.get(0), field, name, pos, cx)?;
                let len = self.arg(a, 1, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let window = match len.literal() {
                    Some(n) => Tx::num(n - 1.0),
                    None => Tx::from(format!("{} - 1", len.arg()), Ty::Num, &[&len]),
                };
                // Aroon's line over n - 1 bars gives the bars since the extreme of n bars; on tied
                // extremes it counts from the most recent one
                let aroon = self.series_call("aroon", &[&window], cx);
                let text = format!(
                    "{}.{line} * {} / 100 - {}",
                    aroon.text,
                    window.arg(),
                    window.arg()
                );
                one(Tx::from(text, Ty::Num, &[&aroon, &window]))
            }
            "ta.stdev" | "ta.variance" => {
                let s = self.arg(a, 0, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(a, 1, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let biased = self.arg_or(a, 2, Tx::atom("true", Ty::Bool, true, true), cx)?;
                let nsl = name.trim_start_matches("ta.");
                let base = plain(nsl, &[&s, &len], s.ty);
                match biased.text.as_str() {
                    "true" => one(base),
                    "false" => {
                        let scale = format!("{} / ({} - 1)", len.arg(), len.arg());
                        let text = if nsl == "stdev" {
                            format!("{} * sqrt({scale})", base.text)
                        } else {
                            format!("{} * {scale}", base.text)
                        };
                        one(Tx::from(text, s.ty, &[&base, &len]))
                    }
                    _ => Err(Miss::new(
                        pos,
                        name,
                        "`biased` must be true or false in the text",
                    )),
                }
            }
            "ta.correlation" => {
                let x = self.arg(a, 0, name, pos, cx)?;
                let x = self.series_arg(x, name, pos)?;
                let y = self.arg(a, 1, name, pos, cx)?;
                let y = self.series_arg(y, name, pos)?;
                let len = self.arg(a, 2, name, pos, cx)?;
                let len = self.fixed_arg(len);
                one(plain("correlation", &[&x, &y, &len], Ty::Num))
            }
            "ta.valuewhen" => {
                let c = self.arg(a, 0, name, pos, cx)?;
                let c = self.series_arg(c, name, pos)?;
                let s = self.arg(a, 1, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let k = self.arg_or(a, 2, Tx::num(0.0), cx)?;
                let k = self.fixed_arg(k);
                one(plain("value_when", &[&c, &s, &k], s.ty))
            }
            "ta.barssince" => {
                let c = self.arg(a, 0, name, pos, cx)?;
                let c = self.series_arg(c, name, pos)?;
                one(plain("bars_since", &[&c], Ty::Num))
            }
            "ta.range" => {
                let s = self.arg(a, 0, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(a, 1, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let hi = plain("highest", &[&s, &len], s.ty);
                let lo = plain("lowest", &[&s, &len], s.ty);
                one(Tx::from(
                    format!("{} - {}", hi.text, lo.text),
                    s.ty,
                    &[&hi, &lo],
                ))
            }
            "ta.macd" => {
                let s = self.arg(a, 0, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let mut lens = Vec::new();
                for (i, d) in [(1, 12.0), (2, 26.0), (3, 9.0)] {
                    let t = self.arg_or(a, i, Tx::num(d), cx)?;
                    lens.push(self.fixed_arg(t));
                }
                let base = plain("macd", &[&s, &lens[0], &lens[1], &lens[2]], Ty::Num);
                Ok(self.record(&base, &["line", "signal", "hist"]))
            }
            "ta.stoch" => self.stoch(a, pos, cx),
            "ta.wpr" | "ta.atr" => {
                let len = self.arg(a, 0, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let nsl = if name == "ta.wpr" { "willr" } else { "atr" };
                one(self.series_call(nsl, &[&len], cx))
            }
            "ta.tr" => {
                let handle = self.arg_or(a, 0, Tx::atom("false", Ty::Bool, true, true), cx)?;
                let tr = self.series_call("tr", &[], cx);
                if handle.text == "true" {
                    let (h, l) = (self.field("high", cx), self.field("low", cx));
                    let text = format!("{} ?? {} - {}", tr.text, h.text, l.text);
                    return one(Tx::from(text, Ty::Num, &[&tr]));
                }
                one(tr)
            }
            "ta.dmi" => {
                let di = self.arg(a, 0, name, pos, cx)?;
                let smoothing = self.arg(a, 1, name, pos, cx)?;
                if di.text != smoothing.text {
                    return Err(Miss::new(
                        pos,
                        name,
                        "ta.dmi is translated only when the DI length equals the ADX smoothing",
                    ));
                }
                let di = self.fixed_arg(di);
                let base = self.series_call("adx", &[&di], cx);
                Ok(self.record(&base, &["plus_di", "minus_di", "adx"]))
            }
            "ta.supertrend" => {
                let factor = self.arg(a, 0, name, pos, cx)?;
                let factor = self.fixed_arg(factor);
                let period = self.arg(a, 1, name, pos, cx)?;
                let period = self.fixed_arg(period);
                let base = self.series_call("supertrend", &[&period, &factor], cx);
                let line = member(&base, "line");
                // The language's direction is 1 in an uptrend; Pine's is -1, so it is negated
                let direction = member(&base, "direction");
                let negated = Tx::from(format!("-{}", direction.text), Ty::Num, &[&direction]);
                Ok(Val::Many(vec![line, negated]))
            }
            "ta.sar" => {
                let mut parts = Vec::new();
                for i in 0..3 {
                    let t = self.arg(a, i, name, pos, cx)?;
                    parts.push(self.fixed_arg(t));
                }
                one(self.series_call("psar", &[&parts[0], &parts[1], &parts[2]], cx))
            }
            "ta.bb" => {
                let s = self.arg(a, 0, name, pos, cx)?;
                let s = self.series_arg(s, name, pos)?;
                let len = self.arg(a, 1, name, pos, cx)?;
                let len = self.fixed_arg(len);
                let mult = self.arg(a, 2, name, pos, cx)?;
                let mult = self.fixed_arg(mult);
                let base = plain("bbands", &[&s, &len, &mult], Ty::Num);
                Ok(self.record(&base, &["middle", "upper", "lower"]))
            }
            "ta.kc" => self.keltner(a, pos, cx),
            "ta.pivothigh" | "ta.pivotlow" => self.pivot(name, a, pos, cx),
            "ta.vwap" => {
                if a.get(1).is_some() || a.get(2).is_some() {
                    return Err(Miss::new(
                        pos,
                        name,
                        "ta.vwap with an anchor or bands is not supported; vwap restarts each session",
                    ));
                }
                self.needs_field(a.get(0), "hlc3", name, pos, cx)?;
                one(self.series_call("vwap", &[], cx))
            }
            _ => Err(Miss::new(pos, name, format!("`{name}` has no counterpart"))),
        }
    }

    fn stoch(&mut self, a: &Args<'_>, pos: Pos, cx: &Cx) -> TResult<Val> {
        let name = "ta.stoch";
        let s = self.arg(a, 0, name, pos, cx)?;
        let s = self.series_arg(s, name, pos)?;
        let h = self.arg(a, 1, name, pos, cx)?;
        let h = self.series_arg(h, name, pos)?;
        let l = self.arg(a, 2, name, pos, cx)?;
        let l = self.series_arg(l, name, pos)?;
        let len = self.arg(a, 3, name, pos, cx)?;
        let len = self.fixed_arg(len);
        if (s.field, h.field, l.field) == (Some("close"), Some("high"), Some("low")) {
            let one = Tx::num(1.0);
            let base = self.series_call("stoch", &[&len, &one, &one], cx);
            return Ok(Val::One(member(&base, "k")));
        }
        let lo = plain("lowest", &[&l, &len], Ty::Num);
        let hi = plain("highest", &[&h, &len], Ty::Num);
        let text = format!(
            "100 * ({} - {}) / ({} - {})",
            s.arg(),
            lo.text,
            hi.text,
            lo.text
        );
        Ok(Val::One(Tx::from(text, Ty::Num, &[&s, &lo, &hi])))
    }

    fn keltner(&mut self, a: &Args<'_>, pos: Pos, cx: &Cx) -> TResult<Val> {
        let name = "ta.kc";
        let s = self.arg(a, 0, name, pos, cx)?;
        let s = self.series_arg(s, name, pos)?;
        let len = self.arg(a, 1, name, pos, cx)?;
        let len = self.fixed_arg(len);
        let mult = self.arg(a, 2, name, pos, cx)?;
        let true_range = self.arg_or(a, 3, Tx::atom("true", Ty::Bool, true, true), cx)?;
        let (h, l) = (self.field("high", cx), self.field("low", cx));
        // Pine smooths the range with an EMA, unlike keltner's ATR, so the bands are spelled out
        let tr = self.series_call("tr", &[], cx);
        let range = match (true_range.text.as_str(), true_range.ty) {
            ("true", _) => format!("{} ?? {} - {}", tr.text, h.text, l.text),
            ("false", _) => format!("{} - {}", h.text, l.text),
            (_, Ty::Bool) => format!(
                "if {} then {} ?? {} - {} else {} - {}",
                true_range.arg(),
                tr.text,
                h.text,
                l.text,
                h.text,
                l.text
            ),
            _ => return Err(Miss::new(pos, name, "`useTrueRange` must be true or false")),
        };
        let mid = plain("ema", &[&s, &len], Ty::Num);
        let width = format!("{} * ema({range}, {})", mult.arg(), len.text);
        let upper = Tx::from(format!("{} + {width}", mid.text), Ty::Num, &[&mid, &mult]);
        let lower = Tx::from(format!("{} - {width}", mid.text), Ty::Num, &[&mid, &mult]);
        Ok(Val::Many(vec![mid, upper, lower]))
    }

    // A pivot is the value `right` bars back when no value of the `left` bars before it is
    // beyond it and every value of the `right` bars after it falls short
    fn pivot(&mut self, name: &str, a: &Args<'_>, pos: Pos, cx: &Cx) -> TResult<Val> {
        let high = name == "ta.pivothigh";
        let default = self.field(if high { "high" } else { "low" }, cx);
        let s = self.arg_or(a, 0, default, cx)?;
        let s = self.series_arg(s, name, pos)?;
        let left = self.arg(a, 1, name, pos, cx)?;
        let left = self.fixed_arg(left);
        let right = self.arg(a, 2, name, pos, cx)?;
        let right = self.fixed_arg(right);
        let (extreme, beyond, short) = if high {
            ("highest", ">=", ">")
        } else {
            ("lowest", "<=", "<")
        };
        let at = if right.literal() == Some(0.0) {
            s.text.clone()
        } else {
            format!("{}[{}]", s.arg(), right.text)
        };
        let before = format!(
            "{at} {beyond} {extreme}({}[{} + 1], {})",
            s.arg(),
            right.arg(),
            left.text
        );
        let text = if right.literal() == Some(0.0) {
            format!("if {before} then {at} else na")
        } else {
            format!(
                "if {before} and {at} {short} {extreme}({}, {}) then {at} else na",
                s.text, right.text
            )
        };
        Ok(Val::One(Tx::from(text, s.ty, &[&s, &left, &right])))
    }
}
