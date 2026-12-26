//! Statements: the indicator header, declarations as lets or vars, and assignments, written
//! into the `on bar chart` rule in Pine order.

use std::collections::HashMap;
use std::rc::Rc;

use super::ast::{Block, E, Ex, IfBlock, Pos, S, St};
use super::calls::Args;
use super::model::{Body, Model, Unit, note};
use super::plots::is_drawing;
use super::scope::{Cx, FuncDef, Mapper, Miss, Sym, TResult, Tx, Ty, Val};

/// Maps a parsed Pine script to the indicator's sections.
pub(super) fn map(program: &[S], version: Option<u32>) -> Model {
    let mut m = Mapper::default();
    m.scopes.push(HashMap::new());
    m.bodies.push(Vec::new());
    m.model.title = "Pine indicator".into();
    if let Some(v) = version
        && !matches!(v, 5 | 6)
    {
        m.model.drop(
            Pos { line: 1, col: 1 },
            "//@version",
            &format!("version {v} is read as version 5; names that changed may not translate"),
        );
    }
    m.block(program);
    m.model.rule = m.bodies.pop().unwrap_or_default();
    m.finish();
    m.model
}

// Names a statement list assigns with `:=` or a compound assignment, outside functions
fn assigns(stmts: &[S], name: &str) -> bool {
    stmts.iter().any(|s| match &s.st {
        St::Assign { target, .. } => target == name,
        St::If(b) => if_assigns(b, name),
        St::Switch(b) => b.cases.iter().any(|(_, body)| assigns(body, name)),
        St::For { body, .. } => assigns(body, name),
        St::Decl { value, .. } | St::Expr(value) => match &value.ex {
            Ex::Block(b) => match b.as_ref() {
                Block::If(i) => if_assigns(i, name),
                Block::Switch(sw) => sw.cases.iter().any(|(_, body)| assigns(body, name)),
            },
            _ => false,
        },
        _ => false,
    })
}

fn if_assigns(b: &IfBlock, name: &str) -> bool {
    b.branches.iter().any(|(_, body)| assigns(body, name))
        || b.otherwise.as_ref().is_some_and(|body| assigns(body, name))
}

impl Mapper {
    /// Translates a statement list in order.
    pub(super) fn block(&mut self, stmts: &[S]) {
        for (i, s) in stmts.iter().enumerate() {
            let rest = stmts.get(i + 1..).unwrap_or(&[]);
            if let Err(miss) = self.statement(s, rest) {
                self.missed(s, &miss);
            }
        }
    }

    // Records a statement that could not be translated and leaves a comment in its place
    fn missed(&mut self, s: &S, miss: &Miss) {
        self.model.drop(miss.pos, &miss.what, &miss.message);
        if let St::Decl { targets, .. } = &s.st {
            for t in targets {
                self.bind(t, Sym::Dropped);
            }
        }
        let comment = Unit::comment(s.pos, note(miss.pos, &miss.what, &s.text));
        let top = self.bodies.len() == 1 && self.scopes.len() == 1;
        match &s.st {
            St::Expr(_) if top => self.model.plots.push(comment),
            St::Decl { .. } | St::Func { .. } if top => self.model.lets.push(comment),
            _ => self.push(comment),
        }
    }

    fn statement(&mut self, s: &S, rest: &[S]) -> TResult<()> {
        match &s.st {
            St::Func { name, params, body } => {
                let def = FuncDef {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    pos: s.pos,
                };
                self.bind(name, Sym::Func(Rc::new(def)));
                Ok(())
            }
            St::Decl {
                targets,
                var,
                ty,
                value,
            } => self.decl(s, targets, *var, ty.as_deref(), value, rest),
            St::Assign { target, op, value } => self.assign(s.pos, target, op, value),
            St::If(b) => {
                let unit = self.if_unit(s.pos, b, None)?;
                self.push(unit);
                Ok(())
            }
            St::Switch(b) => {
                let unit = self.switch_unit(s.pos, b, None)?;
                self.push(unit);
                Ok(())
            }
            St::For {
                var,
                from,
                to,
                step,
                body,
            } => self.for_loop(s.pos, var, from, to, step.as_ref(), body),
            St::Expr(e) => self.expr_statement(s, e),
            St::Unsupported { what, message } => {
                Err(Miss::new(s.pos, what.clone(), message.clone()))
            }
        }
    }

    fn expr_statement(&mut self, s: &S, e: &E) -> TResult<()> {
        let Ex::Call(name, args) = &e.ex else {
            return Ok(());
        };
        match name.as_str() {
            "indicator" | "study" | "strategy" => self.header(name, args, e.pos),
            n if is_drawing(n) => {
                if self.bodies.len() > 1 || self.scopes.len() > 1 {
                    return Err(Miss::new(
                        e.pos,
                        n,
                        format!("{n} draws at the top level only"),
                    ));
                }
                self.draw(n, args, e.pos, &s.text).map(|_| ())
            }
            _ => self.val(e, &Cx::default()).map(|_| ()),
        }
    }

    fn header(&mut self, name: &str, args: &[super::ast::Arg], pos: Pos) -> TResult<()> {
        let a = Args::bind(args, &["title", "shorttitle", "overlay"]);
        if let Some(Ex::Str(t)) = a.get(0).map(|e| &e.ex) {
            self.model.title = t.clone();
        }
        self.model.overlay = matches!(a.get(2).map(|e| &e.ex), Some(Ex::Bool(true)));
        if args.iter().any(|x| x.name.as_deref() == Some("timeframe")) {
            self.model.drop(
                pos,
                "indicator timeframe",
                "an indicator runs at the chart's timeframe; read longer ones with request.security",
            );
        }
        if name == "strategy" {
            return Err(Miss::new(
                pos,
                "strategy",
                "strategy() scripts are written in the strategy language; the script is read as an indicator",
            ));
        }
        Ok(())
    }

    fn decl(
        &mut self,
        s: &S,
        targets: &[String],
        var: bool,
        ty: Option<&str>,
        value: &E,
        rest: &[S],
    ) -> TResult<()> {
        let pos = s.pos;
        if let [target] = targets {
            if let Ex::Call(name, args) = &value.ex {
                if (name == "input" || name.starts_with("input.")) && !var {
                    let sym = self.input_decl(target, name, args, pos, &s.text)?;
                    self.bind(target, sym);
                    return Ok(());
                }
                if matches!(name.as_str(), "plot" | "hline") {
                    if self.bodies.len() > 1 || self.scopes.len() > 1 {
                        return Err(Miss::new(
                            pos,
                            name.clone(),
                            format!("{name} draws at the top level only"),
                        ));
                    }
                    if let Some(sym) = self.draw(name, args, pos, &s.text)? {
                        self.bind(target, sym);
                    }
                    return Ok(());
                }
            }
            let declared = ty.and_then(Ty::of_keyword);
            if ty == Some("color") && (var || assigns(rest, target)) {
                return Err(Miss::new(
                    pos,
                    "color var",
                    "a color kept from bar to bar has no counterpart",
                ));
            }
            let stateful = var || assigns(rest, target);
            if let Ex::Block(block) = &value.ex {
                if !stateful && let Ok(t) = self.block_value(block, pos, &Cx::default()) {
                    return self.settle(pos, target, t, value, false, declared, false);
                }
                let id = self.new_var(pos, target, declared.unwrap_or(Ty::Num), None)?;
                self.bind(target, Sym::Var(id));
                let unit = match block.as_ref() {
                    Block::If(b) => self.if_unit(pos, b, Some(id))?,
                    Block::Switch(b) => self.switch_unit(pos, b, Some(id))?,
                };
                self.push(unit);
                return Ok(());
            }
            let t = self.one(value, &Cx::default())?;
            return self.settle(pos, target, t, value, stateful, declared, var);
        }
        if var {
            return Err(Miss::new(
                pos,
                "var tuple",
                "a tuple cannot be declared with var",
            ));
        }
        let Val::Many(items) = self.val(value, &Cx::default())? else {
            return Err(Miss::new(pos, "tuple", "the value is not a tuple"));
        };
        if items.len() != targets.len() {
            return Err(Miss::new(
                pos,
                "tuple",
                "the tuple has another number of values",
            ));
        }
        for (target, t) in targets.iter().zip(items) {
            if target == "_" {
                continue;
            }
            let stateful = assigns(rest, target);
            self.settle(pos, target, t, value, stateful, None, false)?;
        }
        Ok(())
    }

    // Binds a declared name: a let when it is a series value set once, else a var set in the rule
    #[allow(clippy::too_many_arguments)]
    fn settle(
        &mut self,
        pos: Pos,
        target: &str,
        t: Tx,
        ast: &E,
        stateful: bool,
        declared: Option<Ty>,
        var_keyword: bool,
    ) -> TResult<()> {
        if !stateful && t.pure {
            let name = self.names.fresh(target);
            self.model
                .lets
                .push(Unit::line(pos, target, format!("let {name} = {}", t.text)));
            let tx = Tx {
                text: name,
                atom: true,
                ..t
            };
            self.bind(
                target,
                Sym::Let {
                    tx,
                    ast: ast.clone(),
                },
            );
            return Ok(());
        }
        let ty = declared.unwrap_or(if t.ty == Ty::Na { Ty::Num } else { t.ty });
        let initial = (var_keyword && t.constant).then_some(&t);
        let id = self.new_var(pos, target, ty, initial)?;
        self.bind(target, Sym::Var(id));
        if var_keyword && t.constant {
            return Ok(());
        }
        let name = self
            .vars
            .get(id)
            .map(|v| v.name.clone())
            .unwrap_or_default();
        let set = Unit::line(pos, target, format!("set {name} = {}", t.text));
        if var_keyword {
            let flag = self.first_bar();
            self.push(Unit {
                pos,
                what: target.to_owned(),
                body: Body::Block {
                    head: format!("if {flag} then"),
                    body: vec![set],
                    parts: Vec::new(),
                },
            });
        } else {
            self.push(set);
        }
        Ok(())
    }

    fn assign(&mut self, pos: Pos, target: &str, op: &str, value: &E) -> TResult<()> {
        let Some(Sym::Var(id)) = self.lookup(target).cloned() else {
            return Err(Miss::new(
                pos,
                target,
                format!("`{target}` is assigned but was not translated as a var"),
            ));
        };
        let t = self.one(value, &Cx::default())?;
        let name = self
            .vars
            .get(id)
            .map(|v| v.name.clone())
            .unwrap_or_default();
        let text = match op {
            ":=" => t.text.clone(),
            "%=" => {
                let q = format!("{name} / {}", t.arg());
                format!(
                    "{name} - {} * (if {q} < 0 then ceil({q}) else floor({q}))",
                    t.arg()
                )
            }
            other => format!("{name} {} {}", other.trim_end_matches('='), t.arg()),
        };
        self.push(Unit::line(pos, target, format!("set {name} = {text}")));
        Ok(())
    }
}
