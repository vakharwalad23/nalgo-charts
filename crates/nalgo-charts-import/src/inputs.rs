//! Inputs: `input.int`, `input.float`, `input.bool`, `input.string`, `input.color`,
//! `input.source` and plain `input`, as inputs a run can change.

use super::ast::{Arg, E, Ex, Pos};
use super::calls::Args;
use super::expr::FIELDS;
use super::model::{Unit, note};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Ty};

const SIGNATURE: [&str; 5] = ["defval", "title", "minval", "maxval", "step"];

impl Mapper {
    /// Declares the input a Pine name is bound to.
    pub(super) fn input_decl(
        &mut self,
        target: &str,
        call: &str,
        args: &[Arg],
        pos: Pos,
        source: &str,
    ) -> TResult<Sym> {
        let a = Args::bind(args, &SIGNATURE);
        let default = a
            .get(0)
            .ok_or_else(|| Miss::new(pos, call, "an input needs a default value"))?;
        let is_source = call == "input.source"
            || (call == "input"
                && matches!(&default.ex, Ex::Name(n) if FIELDS.contains(&n.as_str())));
        if is_source {
            return self.source_input(target, default, pos);
        }
        if matches!(
            call,
            "input.timeframe"
                | "input.session"
                | "input.symbol"
                | "input.time"
                | "input.price"
                | "input.text_area"
                | "input.enum"
        ) {
            if call == "input.timeframe"
                && let Ex::Str(tf) = &default.ex
            {
                self.model.drop(
                    pos,
                    call,
                    "timeframes are written in the text here; the default is used as a fixed value",
                );
                self.model
                    .inputs
                    .push(Unit::comment(pos, note(pos, call, source)));
                return Ok(Sym::Value(Tx::atom(
                    nalgo_charts_lang::printer::quote(tf),
                    Ty::Str,
                    true,
                    true,
                )));
            }
            return Err(Miss::new(pos, call, format!("{call} has no counterpart")));
        }
        let cx = Cx::default();
        let value = self.one(default, &cx)?;
        if !value.constant {
            return Err(Miss::new(
                pos,
                call,
                "an input's default must be a value written in the text",
            ));
        }
        let name = self.names.fresh(target);
        let mut text = format!("input {name} = {}", value.text);
        if value.ty == Ty::Num {
            for (i, word) in [(2, "min"), (3, "max"), (4, "step")] {
                if let Some(e) = a.get(i) {
                    let bound = self.one(e, &cx)?;
                    if bound.literal().is_some() {
                        text.push_str(&format!(" {word} {}", bound.text));
                    }
                }
            }
        }
        if value.ty == Ty::Str
            && let Some(Arg {
                value:
                    E {
                        ex: Ex::Tuple(options),
                        ..
                    },
                ..
            }) = args.iter().find(|x| x.name.as_deref() == Some("options"))
        {
            let mut choices = Vec::new();
            for o in options {
                if let Ex::Str(s) = &o.ex {
                    choices.push(nalgo_charts_lang::printer::quote(s));
                }
            }
            if !choices.is_empty() {
                text.push_str(&format!(" choices {}", choices.join(", ")));
            }
        }
        self.model.inputs.push(Unit::line(pos, call, text));
        Ok(Sym::Value(Tx {
            alpha: value.alpha,
            ..Tx::atom(name, value.ty, true, true)
        }))
    }

    // A source input: a choice of bar field, and the series it picks
    fn source_input(&mut self, target: &str, default: &E, pos: Pos) -> TResult<Sym> {
        let Ex::Name(field) = &default.ex else {
            return Err(Miss::new(
                pos,
                "input.source",
                "a source input is translated only with a bar field as its default",
            ));
        };
        if !FIELDS.contains(&field.as_str()) {
            return Err(Miss::new(
                pos,
                "input.source",
                "a source input is translated only with a bar field as its default",
            ));
        }
        let choice = self.names.fresh(&format!("{target}_field"));
        let options: Vec<String> = FIELDS
            .iter()
            .filter(|f| **f != "volume")
            .map(|f| nalgo_charts_lang::printer::quote(f))
            .collect();
        self.model.inputs.push(Unit::line(
            pos,
            "input.source",
            format!(
                "input {choice} = {} choices {}",
                nalgo_charts_lang::printer::quote(field),
                options.join(", ")
            ),
        ));
        let mut chain = "chart.ohlc4".to_owned();
        for f in FIELDS
            .iter()
            .rev()
            .filter(|f| !matches!(**f, "volume" | "ohlc4"))
        {
            chain = format!("if {choice} == \"{f}\" then chart.{f} else {chain}");
        }
        let name = self.names.fresh(target);
        self.model.lets.push(Unit::line(
            pos,
            "input.source",
            format!("let {name} = {chain}"),
        ));
        let tx = Tx::atom(name, Ty::Num, true, false);
        Ok(Sym::Let {
            tx,
            ast: default.clone(),
        })
    }

    /// An input written inside an expression, declared under a name from its title.
    pub(super) fn inline_input(&mut self, call: &str, args: &[Arg], pos: Pos) -> TResult<Tx> {
        let a = Args::bind(args, &SIGNATURE);
        let wanted = match a.get(1).map(|e| &e.ex) {
            Some(Ex::Str(title)) => title.clone(),
            _ => "input".to_owned(),
        };
        match self.input_decl(&wanted, call, args, pos, "")? {
            Sym::Value(t) | Sym::Let { tx: t, .. } => Ok(t),
            _ => Err(Miss::new(pos, call, "the input could not be declared")),
        }
    }
}
