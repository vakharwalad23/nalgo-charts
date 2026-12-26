//! Blocks of the `on bar chart` rule: bodies in scopes of their own, and `if`, `switch` and
//! counted `for` blocks.

use std::collections::HashMap;

use super::ast::{E, Ex, IfBlock, Pos, S, St, SwitchBlock};
use super::model::{Body, Unit};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Ty};

impl Mapper {
    /// Translates a body in a scope of its own; with `result`, its last value sets that var.
    pub(super) fn body(&mut self, stmts: &[S], result: Option<usize>) -> TResult<Vec<Unit>> {
        self.scopes.push(HashMap::new());
        self.bodies.push(Vec::new());
        let (last, init) = match (result, stmts.split_last()) {
            (Some(_), Some((last, init))) if matches!(last.st, St::Expr(_)) => (Some(last), init),
            _ => (None, stmts),
        };
        self.block(init);
        let mut outcome = Ok(());
        if let (
            Some(id),
            Some(S {
                st: St::Expr(e),
                pos,
                ..
            }),
        ) = (result, last)
        {
            match self.one(e, &Cx::default()) {
                Ok(t) => {
                    let name = self
                        .vars
                        .get(id)
                        .map(|v| v.name.clone())
                        .unwrap_or_default();
                    self.push(Unit::line(
                        *pos,
                        "value",
                        format!("set {name} = {}", t.text),
                    ));
                }
                Err(m) => outcome = Err(m),
            }
        }
        let units = self.bodies.pop().unwrap_or_default();
        self.scopes.pop();
        outcome.map(|()| units)
    }

    pub(super) fn if_unit(
        &mut self,
        pos: Pos,
        b: &IfBlock,
        result: Option<usize>,
    ) -> TResult<Unit> {
        let mut head = String::new();
        let mut body = Vec::new();
        let mut parts = Vec::new();
        for (i, (condition, stmts)) in b.branches.iter().enumerate() {
            let c = self.one(condition, &Cx::default())?;
            let units = self.body(stmts, result)?;
            if i == 0 {
                head = format!("if {} then", c.text);
                body = units;
            } else {
                parts.push((format!("elif {} then", c.text), units));
            }
        }
        if let Some(stmts) = &b.otherwise {
            parts.push(("else".to_owned(), self.body(stmts, result)?));
        }
        Ok(Unit {
            pos,
            what: "if".into(),
            body: Body::Block { head, body, parts },
        })
    }

    pub(super) fn switch_unit(
        &mut self,
        pos: Pos,
        b: &SwitchBlock,
        result: Option<usize>,
    ) -> TResult<Unit> {
        let mut branches = Vec::new();
        let mut otherwise = None;
        for (value, stmts) in &b.cases {
            match (value, &b.subject) {
                (None, _) => otherwise = Some(stmts.clone()),
                (Some(v), Some(subject)) => branches.push((
                    E {
                        ex: Ex::Binary("==", Box::new(subject.clone()), Box::new(v.clone())),
                        pos: v.pos,
                    },
                    stmts.clone(),
                )),
                (Some(c), None) => branches.push((c.clone(), stmts.clone())),
            }
        }
        if branches.is_empty() {
            return Err(Miss::new(pos, "switch", "a switch without cases"));
        }
        self.if_unit(
            pos,
            &IfBlock {
                branches,
                otherwise,
            },
            result,
        )
    }

    pub(super) fn for_loop(
        &mut self,
        pos: Pos,
        var: &str,
        from: &E,
        to: &E,
        step: Option<&E>,
        stmts: &[S],
    ) -> TResult<()> {
        let cx = Cx::default();
        let a = self.one(from, &cx)?;
        let b = self.one(to, &cx)?;
        if let Some(step) = step {
            let s = self.one(step, &cx)?;
            if !matches!(s.literal(), Some(v) if v.abs() == 1.0) {
                return Err(Miss::new(
                    step.pos,
                    "for ... by",
                    "counted loops step by one",
                ));
            }
        }
        let name = self.names.fresh(var);
        self.scopes.push(HashMap::new());
        self.bind(
            var,
            Sym::Value(Tx::atom(name.clone(), Ty::Num, false, false)),
        );
        let units = self.body(stmts, None);
        self.scopes.pop();
        self.push(Unit {
            pos,
            what: "for".into(),
            body: Body::Block {
                head: format!("for {name} in {} to {}", a.text, b.text),
                body: units?,
                parts: Vec::new(),
            },
        });
        Ok(())
    }
}
