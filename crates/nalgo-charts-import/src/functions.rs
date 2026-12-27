//! User functions: a one-expression function becomes a `define`; other functions are written
//! out where they are called, with locals of their own at each call, as Pine keeps them.

use std::collections::HashMap;

use super::ast::{Arg, Block, E, Ex, Pos, S, St};
use super::calls::Args;
use super::model::Unit;
use super::scope::{Cx, FuncDef, Mapper, Miss, Sym, TResult, Tx, Ty, Val};

/// A define written for a function, with what its body reads.
#[derive(Clone, Debug)]
pub(super) struct Define {
    pub name: String,
    pub pure: bool,
    pub ty: Ty,
}

// Whether every branch of a block is one expression, so the block is a value
fn simple_block(block: &Block) -> bool {
    let one = |body: &[S]| {
        matches!(
            body,
            [S {
                st: St::Expr(_),
                ..
            }]
        )
    };
    match block {
        Block::If(b) => {
            b.branches.iter().all(|(_, body)| one(body)) && b.otherwise.as_deref().is_none_or(one)
        }
        Block::Switch(s) => s.cases.iter().all(|(_, body)| one(body)),
    }
}

// A trailing `if` or `switch` whose branches are values is the function's result
fn normalized(def: &FuncDef) -> FuncDef {
    let mut def = def.clone();
    if let Some(last) = def.body.last_mut() {
        let block = match &last.st {
            St::If(b) => Some(Block::If(b.clone())),
            St::Switch(s) => Some(Block::Switch(s.clone())),
            _ => None,
        };
        if let Some(block) = block.filter(simple_block) {
            last.st = St::Expr(E {
                ex: Ex::Block(Box::new(block)),
                pos: last.pos,
            });
        }
    }
    def
}

// Whether a body is local values set once and a final value, so it can be substituted
fn substitutable(body: &[S]) -> bool {
    let Some((last, init)) = body.split_last() else {
        return false;
    };
    let last_ok = match &last.st {
        St::Expr(E {
            ex: Ex::Block(b), ..
        }) => simple_block(b),
        St::Expr(_) => true,
        _ => false,
    };
    last_ok
        && init.iter().all(|s| match &s.st {
            St::Decl {
                var: false, value, ..
            } => !matches!(value.ex, Ex::Block(_)),
            _ => false,
        })
        && init.iter().all(|s| match &s.st {
            St::Decl { targets, .. } => !targets.iter().any(|t| {
                body.iter()
                    .any(|b| matches!(&b.st, St::Assign { target, .. } if target == t))
            }),
            _ => true,
        })
}

// Whether an expression calls a function defined in the script
fn calls_user(e: &E, m: &Mapper) -> bool {
    match &e.ex {
        Ex::Call(name, args) => {
            matches!(m.lookup(name), Some(Sym::Func(_)))
                || args.iter().any(|a| calls_user(&a.value, m))
        }
        Ex::Index(a, b) | Ex::Binary(_, a, b) => calls_user(a, m) || calls_user(b, m),
        Ex::Unary(_, a) => calls_user(a, m),
        Ex::Ternary(a, b, c) => calls_user(a, m) || calls_user(b, m) || calls_user(c, m),
        Ex::Tuple(items) => items.iter().any(|i| calls_user(i, m)),
        _ => false,
    }
}

// Bounds on writing out user functions, so a hostile script cannot exhaust the stack or memory
const MAX_CALL_DEPTH: usize = 16;
const MAX_EXPANSION_BYTES: usize = 65_536;

impl Mapper {
    pub(super) fn call_user(
        &mut self,
        def: &FuncDef,
        args: &[Arg],
        pos: Pos,
        cx: &Cx,
    ) -> TResult<Val> {
        if self.calling.contains(&def.name) {
            return Err(Miss::new(
                pos,
                "recursion",
                format!("`{}` calls itself; recursion is not supported", def.name),
            ));
        }
        let names: Vec<&str> = def.params.iter().map(|(n, _)| n.as_str()).collect();
        let bound = Args::bind(args, &names);
        let mut values = Vec::with_capacity(names.len());
        for (i, (param, default)) in def.params.iter().enumerate() {
            let e = bound.get(i).or(default.as_ref()).ok_or_else(|| {
                Miss::new(pos, def.name.clone(), format!("`{param}` is not given"))
            })?;
            values.push(self.one(e, cx)?);
        }
        if self.calling.len() >= MAX_CALL_DEPTH {
            return Err(Miss::new(
                pos,
                def.name.clone(),
                "functions call each other too deeply to translate",
            ));
        }
        self.calling.push(def.name.clone());
        let out = self.expand(def, &values, pos, cx);
        self.calling.pop();
        let size = match &out {
            Ok(Val::One(t)) => t.text.len(),
            Ok(Val::Many(ts)) => ts.iter().map(|t| t.text.len()).sum(),
            Err(_) => 0,
        };
        if size > MAX_EXPANSION_BYTES {
            return Err(Miss::new(
                pos,
                def.name.clone(),
                "the function grows too large when written out; call it fewer times",
            ));
        }
        out
    }

    fn expand(&mut self, def: &FuncDef, values: &[Tx], pos: Pos, cx: &Cx) -> TResult<Val> {
        let def = &normalized(def);
        if let [
            S {
                st: St::Expr(body), ..
            },
        ] = def.body.as_slice()
            && cx.htf.is_none()
            && let Some(d) = self.define(def, body)
        {
            let parts: Vec<String> = values.iter().map(|v| v.text.clone()).collect();
            let refs: Vec<&Tx> = values.iter().collect();
            let mut t = Tx::from(format!("{}({})", d.name, parts.join(", ")), d.ty, &refs);
            t.atom = true;
            t.constant = false;
            t.pure = d.pure && values.iter().all(|v| v.pure);
            return Ok(Val::One(t));
        }
        self.scopes.push(HashMap::new());
        for ((param, _), value) in def.params.iter().zip(values) {
            self.bind(param, Sym::Value(value.clone()));
        }
        let out = if substitutable(&def.body) {
            self.substitute(&def.body, cx)
        } else if cx.htf.is_some() {
            Err(Miss::new(
                pos,
                def.name.clone(),
                "a function with statements cannot be read at another timeframe",
            ))
        } else {
            self.inline(def, pos)
        };
        self.scopes.pop();
        out
    }

    // A define for a one-expression function, written once; `None` when the body cannot be one
    fn define(&mut self, def: &FuncDef, body: &E) -> Option<Define> {
        if let Some(known) = self.defines.get(&def.name) {
            return known.clone();
        }
        if calls_user(body, self) {
            self.defines.insert(def.name.clone(), None);
            return None;
        }
        let name = self.names.fresh(&def.name);
        let mut params = Vec::new();
        self.scopes.push(HashMap::new());
        for (p, _) in &def.params {
            let n = self.names.fresh(p);
            self.bind(p, Sym::Value(Tx::atom(n.clone(), Ty::Num, true, false)));
            params.push(n);
        }
        let fixed = std::mem::replace(&mut self.param_fixed, false);
        let inputs = self.model.inputs.len();
        let result = self.one(body, &Cx::default());
        let used_fixed = std::mem::replace(&mut self.param_fixed, fixed);
        self.scopes.pop();
        let made = match result {
            Ok(t) if !used_fixed && self.model.inputs.len() == inputs => {
                let text = format!("define {name}({}) = {}", params.join(", "), t.text);
                self.model.lets.push(Unit::line(def.pos, &def.name, text));
                Some(Define {
                    name,
                    pure: t.pure,
                    ty: t.ty,
                })
            }
            _ => None,
        };
        self.defines.insert(def.name.clone(), made.clone());
        made
    }

    // Locals become lets when they are series values and are spliced in otherwise
    fn substitute(&mut self, body: &[S], cx: &Cx) -> TResult<Val> {
        let Some((last, init)) = body.split_last() else {
            return Ok(Val::One(Tx::atom("na", Ty::Na, true, true)));
        };
        for s in init {
            let St::Decl { targets, value, .. } = &s.st else {
                continue;
            };
            let v = self.val(value, cx)?;
            let items = match v {
                Val::One(t) => vec![t],
                Val::Many(items) => items,
            };
            for (target, t) in targets.iter().zip(items) {
                if target == "_" {
                    continue;
                }
                let sym = if t.pure && !t.constant && !t.atom && cx.htf.is_none() {
                    let name = self.names.fresh(target);
                    self.model.lets.push(Unit::line(
                        s.pos,
                        target,
                        format!("let {name} = {}", t.text),
                    ));
                    Sym::Value(Tx {
                        text: name,
                        atom: true,
                        ..t
                    })
                } else {
                    Sym::Value(t)
                };
                self.bind(target, sym);
            }
        }
        match &last.st {
            St::Expr(e) => self.val(e, cx),
            _ => Ok(Val::One(Tx::atom("na", Ty::Na, true, true))),
        }
    }

    // The body's statements in the rule where the call is, with the result kept in vars
    fn inline(&mut self, def: &FuncDef, pos: Pos) -> TResult<Val> {
        let Some((last, init)) = def.body.split_last() else {
            return Ok(Val::One(Tx::atom("na", Ty::Na, true, true)));
        };
        let (init, last) = match &last.st {
            St::Expr(e) => (init, Some(e)),
            _ => (def.body.as_slice(), None),
        };
        self.block(init);
        let Some(e) = last else {
            return Ok(Val::One(Tx::atom("na", Ty::Na, true, true)));
        };
        let value = self.val(e, &Cx::default())?;
        let items = match &value {
            Val::One(t) => vec![t.clone()],
            Val::Many(items) => items.clone(),
        };
        let mut out = Vec::with_capacity(items.len());
        for (i, t) in items.iter().enumerate() {
            let wanted = if items.len() == 1 {
                def.name.clone()
            } else {
                format!("{}_{}", def.name, i + 1)
            };
            let ty = if t.ty == Ty::Na { Ty::Num } else { t.ty };
            let id = self.new_var(pos, &wanted, ty, None)?;
            let name = self
                .vars
                .get(id)
                .map(|v| v.name.clone())
                .unwrap_or_default();
            self.push(Unit::line(
                pos,
                &def.name,
                format!("set {name} = {}", t.text),
            ));
            out.push(Tx::atom(name, ty, false, false));
        }
        Ok(match value {
            Val::One(_) => Val::One(
                out.into_iter()
                    .next()
                    .unwrap_or_else(|| Tx::atom("na", Ty::Na, true, true)),
            ),
            Val::Many(_) => Val::Many(out),
        })
    }
}
