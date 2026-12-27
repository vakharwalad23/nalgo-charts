//! Expressions: literals, names, operators and conditionals.

use super::ast::{Block, E, Ex, Pos, S, St};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Ty, Val};

/// Bar fields of Pine and of the chart series.
pub(super) const FIELDS: [&str; 8] = [
    "open", "high", "low", "close", "volume", "hl2", "hlc3", "ohlc4",
];

/// A number as the language writes it: no exponent, no trailing zeros.
pub(super) fn number_text(value: f64) -> String {
    if !value.is_finite() {
        return "na".to_owned();
    }
    let text = format!("{value}");
    if text == "-0" { "0".to_owned() } else { text }
}

impl Mapper {
    /// Translates an expression that gives one value.
    pub(super) fn one(&mut self, e: &E, cx: &Cx) -> TResult<Tx> {
        match self.val(e, cx)? {
            Val::One(t) => Ok(t),
            Val::Many(_) => Err(Miss::new(
                e.pos,
                "tuple",
                "a tuple is used where one value is expected",
            )),
        }
    }

    /// Translates an expression.
    pub(super) fn val(&mut self, e: &E, cx: &Cx) -> TResult<Val> {
        let one = match &e.ex {
            Ex::Num(n) => Tx::num(*n),
            Ex::Str(s) => Tx::atom(nalgo_charts_lang::printer::quote(s), Ty::Str, true, true),
            Ex::Bool(b) => Tx::atom(if *b { "true" } else { "false" }, Ty::Bool, true, true),
            Ex::Na => Tx::atom("na", Ty::Na, true, true),
            Ex::Color(c) => super::colors::literal(c, e.pos)?,
            Ex::Name(name) => self.name(name, e.pos, cx)?,
            Ex::Index(target, offset) => self.index(target, offset, cx)?,
            Ex::Call(name, args) => return self.call(name, args, e.pos, cx),
            Ex::Unary(op, operand) => self.unary(op, operand, cx)?,
            Ex::Binary(op, left, right) => self.binary(op, left, right, e.pos, cx)?,
            Ex::Ternary(c, a, b) => {
                let c = self.one(c, cx)?;
                let a = self.one(a, cx)?;
                let b = self.one(b, cx)?;
                conditional(&c, &a, &b)
            }
            Ex::Tuple(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.one(item, cx)?);
                }
                return Ok(Val::Many(out));
            }
            Ex::Block(block) => self.block_value(block, e.pos, cx)?,
        };
        Ok(Val::One(one))
    }

    fn name(&mut self, name: &str, pos: Pos, cx: &Cx) -> TResult<Tx> {
        match self.lookup(name).cloned() {
            Some(Sym::Value(t)) => return Ok(t),
            Some(Sym::Let { tx, ast }) => {
                if cx.htf.is_none() {
                    return Ok(tx);
                }
                if self.htf_depth > 20 {
                    return Err(Miss::new(pos, name, "the definition is nested too deeply"));
                }
                self.htf_depth += 1;
                let again = self.one(&ast, cx);
                self.htf_depth -= 1;
                return again;
            }
            Some(Sym::Var(id)) => {
                if cx.htf.is_some() {
                    return Err(Miss::new(
                        pos,
                        "request.security",
                        format!("`{name}` keeps state, so it cannot be read at another timeframe"),
                    ));
                }
                let info = self.vars.get(id).cloned();
                return Ok(info.map_or_else(
                    || Tx::atom("na", Ty::Na, true, true),
                    |v| Tx::atom(v.name, v.ty, false, false),
                ));
            }
            Some(Sym::Plot(_) | Sym::Hline(_)) => {
                return Err(Miss::new(
                    pos,
                    name,
                    "a plot or hline handle is read only by fill",
                ));
            }
            Some(Sym::Func(_)) => {
                return Err(Miss::new(pos, name, "a function is used as a value"));
            }
            Some(Sym::Dropped) => {
                return Err(Miss::new(
                    pos,
                    name,
                    format!("reads `{name}`, which was not translated"),
                ));
            }
            None => {}
        }
        self.builtin_name(name, pos, cx)
    }

    /// A bar field of the chart, or of the longer series being read.
    pub(super) fn field(&self, field: &'static str, cx: &Cx) -> Tx {
        let series = cx.htf.as_ref().map_or("chart", |h| h.series.as_str());
        Tx {
            field: Some(field),
            ..Tx::atom(format!("{series}.{field}"), Ty::Num, true, false)
        }
    }

    fn unary(&mut self, op: &str, operand: &E, cx: &Cx) -> TResult<Tx> {
        let t = self.one(operand, cx)?;
        Ok(match op {
            "-" => {
                if let Some(n) = t.literal() {
                    return Ok(Tx::num(-n));
                }
                Tx::from(format!("-{}", t.arg()), Ty::Num, &[&t])
            }
            "not" => Tx::from(format!("not {}", t.arg()), Ty::Bool, &[&t]),
            _ => t,
        })
    }

    fn binary(&mut self, op: &str, left: &E, right: &E, pos: Pos, cx: &Cx) -> TResult<Tx> {
        let a = self.one(left, cx)?;
        let b = self.one(right, cx)?;
        let ty = match op {
            "and" | "or" | "==" | "!=" | "<" | "<=" | ">" | ">=" => Ty::Bool,
            "+" if a.ty == Ty::Str || b.ty == Ty::Str => {
                return Err(Miss::new(
                    pos,
                    "string concatenation",
                    "texts cannot be joined here",
                ));
            }
            _ => Ty::Num,
        };
        if op == "%" {
            let q = format!("{} / {}", a.arg(), b.arg());
            let text = format!(
                "{} - {} * (if {q} < 0 then ceil({q}) else floor({q}))",
                a.arg(),
                b.arg()
            );
            return Ok(Tx::from(text, Ty::Num, &[&a, &b]));
        }
        Ok(Tx::from(
            format!("{} {op} {}", a.arg(), b.arg()),
            ty,
            &[&a, &b],
        ))
    }

    // An `if` or `switch` whose branches are single values, as one conditional value
    pub(super) fn block_value(&mut self, block: &Block, pos: Pos, cx: &Cx) -> TResult<Tx> {
        let branches: Vec<(Option<E>, &[S])> = match block {
            Block::If(b) => {
                let mut v: Vec<(Option<E>, &[S])> = b
                    .branches
                    .iter()
                    .map(|(c, body)| (Some(c.clone()), body.as_slice()))
                    .collect();
                v.push((None, b.otherwise.as_deref().unwrap_or(&[])));
                v
            }
            Block::Switch(s) => {
                let mut v = Vec::new();
                let mut default: &[S] = &[];
                for (value, body) in &s.cases {
                    match (value, &s.subject) {
                        (None, _) => default = body,
                        (Some(v1), Some(subject)) => v.push((
                            Some(E {
                                ex: Ex::Binary(
                                    "==",
                                    Box::new(subject.clone()),
                                    Box::new(v1.clone()),
                                ),
                                pos: v1.pos,
                            }),
                            body.as_slice(),
                        )),
                        (Some(c), None) => v.push((Some(c.clone()), body.as_slice())),
                    }
                }
                v.push((None, default));
                v
            }
        };
        let mut out = Tx::atom("na", Ty::Na, true, true);
        for (condition, body) in branches.iter().rev() {
            let value = match body {
                [] => Tx::atom("na", Ty::Na, true, true),
                [
                    S {
                        st: St::Expr(e), ..
                    },
                ] => self.one(e, cx)?,
                _ => {
                    return Err(Miss::new(
                        pos,
                        "block value",
                        "a branch with several statements gives a value only in a statement",
                    ));
                }
            };
            out = match condition {
                None => value,
                Some(c) => {
                    let c = self.one(c, cx)?;
                    conditional(&c, &value, &out)
                }
            };
        }
        Ok(out)
    }
}

/// `if c then a else b`.
pub(super) fn conditional(c: &Tx, a: &Tx, b: &Tx) -> Tx {
    let ty = if a.ty == Ty::Na { b.ty } else { a.ty };
    let mut t = Tx::from(
        format!("if {} then {} else {}", c.arg(), a.arg(), b.arg()),
        ty,
        &[c, a, b],
    );
    t.alpha = a.alpha.or(b.alpha);
    t
}
