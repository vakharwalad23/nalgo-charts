//! `request.security` on the chart's own symbol: a series built from the chart's bars at the
//! longer timeframe, and the expression read on it.

use nalgo_charts_lang::tree::Timeframe;

use super::ast::{Arg, E, Ex, Pos};
use super::calls::{Args, word};
use super::expr::FIELDS;
use super::model::Unit;
use super::scope::{Cx, Htf, Mapper, Miss, TResult, Tx, Ty, Val};

const SIGNATURE: [&str; 5] = ["symbol", "timeframe", "expression", "gaps", "lookahead"];

/// The language's timeframe for a Pine timeframe string; `None` for the chart's own.
fn timeframe(text: &str) -> Result<Option<String>, ()> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let (digits, unit): (String, String) = t.chars().partition(char::is_ascii_digit);
    let n: u32 = if digits.is_empty() {
        1
    } else {
        digits.parse().map_err(|_| ())?
    };
    let written = match unit.as_str() {
        "" => format!("{n}m"),
        "T" if n == 1 => "tick".to_owned(),
        "T" => format!("{n}t"),
        "S" => format!("{n}s"),
        "D" | "d" => format!("{n}d"),
        "W" | "w" => format!("{n}w"),
        "M" => format!("{n}mo"),
        _ => return Err(()),
    };
    Timeframe::from_text(&written)
        .map(|_| Some(written))
        .ok_or(())
}

fn series_name(tf: &str) -> String {
    match tf {
        "1d" => "day".into(),
        "1w" => "week".into(),
        "1mo" => "month_bars".into(),
        other => format!("bars_{other}"),
    }
}

impl Mapper {
    pub(super) fn security(&mut self, args: &[Arg], pos: Pos, cx: &Cx) -> TResult<Val> {
        let what = "request.security";
        if cx.htf.is_some() {
            return Err(Miss::new(
                pos,
                what,
                "request.security inside request.security is not supported",
            ));
        }
        let a = Args::bind(args, &SIGNATURE);
        let own = match word(a.get(0)) {
            Some("syminfo.tickerid" | "syminfo.ticker") => true,
            _ => matches!(a.get(0).map(|e| &e.ex), Some(Ex::Str(s)) if s.is_empty()),
        };
        if !own {
            return Err(Miss::new(
                pos,
                what,
                "request.security is translated only on the chart's own symbol (syminfo.tickerid)",
            ));
        }
        let tf_text = match a.get(1).map(|e| &e.ex) {
            Some(Ex::Str(s)) => s.clone(),
            Some(Ex::Name(n)) if n == "timeframe.period" => String::new(),
            Some(_) => {
                let t = self.one(
                    a.get(1)
                        .ok_or_else(|| Miss::new(pos, what, "no timeframe"))?,
                    cx,
                )?;
                if t.ty != Ty::Str || !t.constant {
                    return Err(Miss::new(
                        pos,
                        what,
                        "the timeframe must be written in the text",
                    ));
                }
                t.text.trim_matches('"').to_owned()
            }
            None => return Err(Miss::new(pos, what, "request.security needs a timeframe")),
        };
        let tf = timeframe(&tf_text).map_err(|()| {
            Miss::new(
                pos,
                what,
                format!("timeframe {tf_text:?} has no counterpart; use minutes, T, S, D, W or M"),
            )
        })?;
        let expression = a
            .get(2)
            .ok_or_else(|| Miss::new(pos, what, "request.security needs an expression"))?;
        let lookahead = matches!(word(a.get(4)), Some("barmerge.lookahead_on"));
        if word(a.get(3)) == Some("barmerge.gaps_on") {
            return Err(Miss::new(pos, what, "gaps_on has no counterpart"));
        }
        let Some(tf) = tf else {
            return self.val(expression, cx);
        };
        let series = match self.series.get(&tf) {
            Some(s) => s.clone(),
            None => {
                let name = self.names.fresh(&series_name(&tf));
                self.model.series.push(Unit::line(
                    pos,
                    what,
                    format!("series {name} = chart every {tf}"),
                ));
                self.series.insert(tf.clone(), name.clone());
                name
            }
        };
        let htf = Cx {
            htf: Some(Htf {
                series,
                lookahead,
                daily: tf == "1d",
            }),
        };
        if lookahead {
            return self.ahead(expression, &htf, pos);
        }
        self.val(expression, &htf)
    }

    // With lookahead, Pine reads the forming bar of the longer timeframe; only its history is
    // free of look-ahead, so each read must be a step back, which becomes the last closed bar
    fn ahead(&mut self, e: &E, cx: &Cx, pos: Pos) -> TResult<Val> {
        if let Ex::Tuple(items) = &e.ex {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(self.ahead_one(item, cx, pos)?);
            }
            return Ok(Val::Many(out));
        }
        self.ahead_one(e, cx, pos).map(Val::One)
    }

    fn ahead_one(&mut self, e: &E, cx: &Cx, pos: Pos) -> TResult<Tx> {
        let refuse = || {
            Miss::new(
                pos,
                "request.security",
                "with lookahead on, each value must be read one bar back, such as high[1]",
            )
        };
        let Ex::Index(target, offset) = &e.ex else {
            if let Ex::Binary(op, l, r) = &e.ex {
                let a = self.ahead_one(l, cx, pos)?;
                let b = self.ahead_one(r, cx, pos)?;
                return Ok(Tx::from(
                    format!("{} {op} {}", a.arg(), b.arg()),
                    Ty::Num,
                    &[&a, &b],
                ));
            }
            let t = self.one(e, cx)?;
            return if t.constant { Ok(t) } else { Err(refuse()) };
        };
        let back = self.one(offset, &Cx::default())?;
        let Some(k) = back.literal().filter(|k| *k >= 1.0 && k.fract() == 0.0) else {
            return Err(refuse());
        };
        let daily = cx.htf.as_ref().is_some_and(|h| h.daily);
        if let Ex::Name(field) = &target.ex
            && daily
            && k == 1.0
            && matches!(field.as_str(), "open" | "high" | "low" | "close")
        {
            // The previous session's value for every bar of today, as Pine gives it
            let mut t = Tx::atom(format!("prev_session_{field}(chart)"), Ty::Num, true, false);
            t.field = None;
            return Ok(t);
        }
        if let Ex::Name(field) = &target.ex
            && FIELDS.contains(&field.as_str())
            && k == 1.0
        {
            return self.one(target, cx);
        }
        let inner = self.one(target, cx)?;
        if k == 1.0 {
            return Ok(inner);
        }
        let mut t = Tx::from(format!("{}[{}]", inner.arg(), k - 1.0), inner.ty, &[&inner]);
        t.atom = true;
        Ok(t)
    }
}
