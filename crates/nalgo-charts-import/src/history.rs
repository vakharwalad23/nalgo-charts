//! History: `x[n]` on series, and on vars through the vars that keep their earlier values.

use super::ast::{E, Ex};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Ty};

impl Mapper {
    pub(super) fn index(&mut self, target: &E, offset: &E, cx: &Cx) -> TResult<Tx> {
        let back = self.one(offset, cx)?;
        let t = self.one(target, cx)?;
        if t.constant {
            return Ok(t);
        }
        if back.literal() == Some(0.0) {
            return Ok(t);
        }
        if t.pure {
            if !back.constant && !back.pure {
                // A loop counter: the checker allows it on bar fields
                return Ok(Tx {
                    pure: false,
                    atom: true,
                    ..Tx::from(format!("{}[{}]", t.arg(), back.text), t.ty, &[&t])
                });
            }
            if !back.constant {
                return Err(Miss::new(
                    offset.pos,
                    "history",
                    "the bars back must be fixed before the run: a number or an input",
                ));
            }
            let back = self.fixed_arg(back);
            let mut out = Tx::from(format!("{}[{}]", t.arg(), back.text), t.ty, &[&t, &back]);
            out.atom = true;
            return Ok(out);
        }
        let k = self.back(&back, "history", offset.pos)?;
        self.shifted(target, k, cx)
    }

    /// The value of `e` `k` bars ago, reading vars through their earlier values.
    pub(super) fn shifted(&mut self, e: &E, k: usize, cx: &Cx) -> TResult<Tx> {
        if k == 0 {
            return self.one(e, cx);
        }
        let deny = || {
            Miss::new(
                e.pos,
                "history",
                "the history of this value, kept from bar to bar, cannot be read",
            )
        };
        match &e.ex {
            Ex::Name(name) => {
                if let Some(Sym::Var(id)) = self.lookup(name).cloned() {
                    let ty = self.vars.get(id).map_or(Ty::Num, |v| v.ty);
                    let earlier = self.earlier(id, k).ok_or_else(deny)?;
                    return Ok(Tx::atom(earlier, ty, false, false));
                }
                let t = self.one(e, cx)?;
                self.back_of(t, k).ok_or_else(deny)
            }
            Ex::Index(target, offset) => {
                let back = self.one(offset, cx)?;
                let more = self.back(&back, "history", offset.pos)?;
                self.shifted(target, k + more, cx)
            }
            Ex::Unary(op, operand) => {
                let t = self.shifted(operand, k, cx)?;
                Ok(match *op {
                    "-" => Tx::from(format!("-{}", t.arg()), Ty::Num, &[&t]),
                    "not" => Tx::from(format!("not {}", t.arg()), Ty::Bool, &[&t]),
                    _ => t,
                })
            }
            Ex::Binary(op, left, right) => {
                let a = self.shifted(left, k, cx)?;
                let b = self.shifted(right, k, cx)?;
                let ty = match *op {
                    "+" | "-" | "*" | "/" | "%" => Ty::Num,
                    _ => Ty::Bool,
                };
                if *op == "%" {
                    return Err(deny());
                }
                Ok(Tx::from(
                    format!("{} {op} {}", a.arg(), b.arg()),
                    ty,
                    &[&a, &b],
                ))
            }
            Ex::Ternary(c, a, b) => {
                let c = self.shifted(c, k, cx)?;
                let a = self.shifted(a, k, cx)?;
                let b = self.shifted(b, k, cx)?;
                Ok(super::expr::conditional(&c, &a, &b))
            }
            _ => {
                let t = self.one(e, cx)?;
                self.back_of(t, k).ok_or_else(deny)
            }
        }
    }

    // A series value or a constant, `k` bars back
    fn back_of(&self, t: Tx, k: usize) -> Option<Tx> {
        if t.constant {
            return Some(t);
        }
        if !t.pure {
            return None;
        }
        let mut out = Tx::from(format!("{}[{k}]", t.arg()), t.ty, &[&t]);
        out.atom = true;
        Some(out)
    }
}
