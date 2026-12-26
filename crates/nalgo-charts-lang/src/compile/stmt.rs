//! Statements: state and control flow.

use super::{Compiler, Lowered, Scope, Symbol};
use crate::diag::Span;
use crate::ir::{St, Ty};
use crate::tree::{Branch, Expr, Stmt};

impl Compiler<'_> {
    pub(crate) fn body(&mut self, body: &[Stmt], scope: &Scope) -> Vec<St> {
        let mut out = Vec::with_capacity(body.len());
        for (i, stmt) in body.iter().enumerate() {
            self.push(format!("body[{i}]"));
            if let Some(st) = self.stmt(stmt, scope) {
                out.push(st);
            }
            self.pop();
        }
        out
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &Scope) -> Option<St> {
        Some(match stmt {
            Stmt::Comment { .. } => return None,
            Stmt::Set { var, value, span } => return self.set(var, value, *span, scope),
            Stmt::If {
                branches,
                otherwise,
                ..
            } => self.branches(branches, otherwise.as_deref(), scope),
            Stmt::Count {
                var,
                from,
                to,
                body,
                span,
            } => return self.count_loop(var, from, to, body, *span, scope),
            #[cfg(feature = "strategy")]
            _ => return self.strategy_stmt(stmt, scope),
        })
    }

    /// Lowers `e` and checks it has type `ty` (a literal zero fits a percent).
    pub(crate) fn typed(&mut self, e: &Expr, ty: Ty, what: &str, scope: &Scope) -> crate::ir::Ex {
        let l = self.lower(e, scope);
        self.expect(&l, ty, what, e.span);
        l.ex
    }

    pub(crate) fn expect(&mut self, l: &Lowered, ty: Ty, what: &str, span: Span) -> bool {
        if ty.accepts(l.ty) || ty == Ty::Percent && l.is_zero() {
            return true;
        }
        let code = match (ty, l.ty) {
            (Ty::Percent, Ty::Number) | (Ty::Number, Ty::Percent) => "percent_vs_number",
            _ => "type_mismatch",
        };
        let hint = if code == "percent_vs_number" {
            "; write 2% for two percent"
        } else {
            ""
        };
        self.error(
            code,
            format!("{what} needs {}, found {}{hint}", ty.name(), l.ty.name()),
            span,
        );
        false
    }

    fn set(&mut self, var: &str, value: &Expr, span: Span, scope: &Scope) -> Option<St> {
        let v = match self.resolve(var, scope) {
            Some(Symbol::Var(v)) => v,
            Some(other) => {
                self.error(
                    "not_a_var",
                    format!("`{var}` is {}; only a var can be set", other.kind()),
                    span,
                );
                return None;
            }
            None => {
                self.unknown_name(var, span);
                return None;
            }
        };
        #[cfg(feature = "strategy")]
        if !self.var_has_member(var, v, span, scope) {
            return None;
        }
        let ty = self.vars.get(v)?.ty;
        let l = self.lower(value, scope);
        if ty != Ty::Any {
            self.expect(&l, ty, &format!("`{var}`"), value.span);
        }
        Some(St::Set(v, l.ex, span))
    }

    fn branches(&mut self, branches: &[Branch], otherwise: Option<&[Stmt]>, scope: &Scope) -> St {
        let mut out = Vec::with_capacity(branches.len());
        for (i, branch) in branches.iter().enumerate() {
            self.push(format!("branches[{i}]"));
            let condition = self.typed(&branch.condition, Ty::Bool, "the condition", scope);
            let body = self.body(&branch.body, scope);
            self.pop();
            out.push((condition, body));
        }
        let otherwise = match otherwise {
            Some(stmts) => {
                self.push("otherwise");
                let body = self.body(stmts, scope);
                self.pop();
                body
            }
            None => Vec::new(),
        };
        St::If(out, otherwise)
    }
}
