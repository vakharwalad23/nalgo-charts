//! Renames an indicator's names into a strategy's namespace and moves its spans to the line
//! that uses it.

use std::collections::{HashMap, HashSet};

use crate::diag::Span;
use crate::tree::{Event, Expr, ExprKind, Rule, Stmt};

/// Maps an indicator's top-level names to the names they take in the strategy.
pub(crate) struct Renamer<'a> {
    /// Top-level names of the indicator, to their new names.
    pub names: &'a HashMap<String, String>,
    /// The strategy series that stands for the chart.
    pub chart: &'a str,
    /// Every span moves here, so findings point at the `use indicator` line.
    pub span: Span,
}

impl Renamer<'_> {
    fn name(&self, name: &str, locals: &HashSet<String>) -> Option<String> {
        if locals.contains(name) {
            return None;
        }
        if name == crate::compile::CHART {
            return Some(self.chart.to_owned());
        }
        self.names.get(name).cloned()
    }

    /// Renames a top-level name, or keeps it when the indicator does not declare it.
    pub fn top(&self, name: &str) -> String {
        self.name(name, &HashSet::new())
            .unwrap_or_else(|| name.to_owned())
    }

    pub fn expr(&self, e: &mut Expr, locals: &HashSet<String>) {
        e.span = self.span;
        match &mut e.kind {
            ExprKind::Name { name } => {
                if let Some(n) = self.name(name, locals) {
                    *name = n;
                }
            }
            ExprKind::Field { target, .. } => self.expr(target, locals),
            ExprKind::Index { target, offset } => {
                self.expr(target, locals);
                self.expr(offset, locals);
            }
            ExprKind::Call { name, args, named } => {
                if let Some(n) = self.name(name, locals) {
                    *name = n;
                }
                for a in args {
                    self.expr(a, locals);
                }
                for n in named {
                    self.expr(&mut n.value, locals);
                }
            }
            ExprKind::Method { target, args, .. } => {
                self.expr(target, locals);
                for a in args {
                    self.expr(a, locals);
                }
            }
            ExprKind::Unary { operand, .. } => self.expr(operand, locals),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left, locals);
                self.expr(right, locals);
            }
            ExprKind::If {
                condition,
                then,
                otherwise,
            } => {
                self.expr(condition, locals);
                self.expr(then, locals);
                self.expr(otherwise, locals);
            }
            ExprKind::Number { .. }
            | ExprKind::Percent { .. }
            | ExprKind::Bool { .. }
            | ExprKind::Na
            | ExprKind::Text { .. }
            | ExprKind::Time { .. }
            | ExprKind::Duration { .. }
            | ExprKind::Date { .. }
            | ExprKind::Weekday { .. }
            | ExprKind::Color { .. } => {}
        }
    }

    pub fn rule(&self, rule: &mut Rule) {
        rule.span = self.span;
        if let Event::Bar { series } = &mut rule.event {
            *series = self.top(series);
        }
        let locals = HashSet::new();
        if let Some(when) = &mut rule.when {
            self.expr(when, &locals);
        }
        self.body(&mut rule.body, &locals);
    }

    fn body(&self, body: &mut [Stmt], locals: &HashSet<String>) {
        for stmt in body {
            self.stmt(stmt, locals);
        }
    }

    // An indicator rule holds only these statements; the form check refuses the rest
    fn stmt(&self, stmt: &mut Stmt, locals: &HashSet<String>) {
        match stmt {
            Stmt::Set { var, value, span } => {
                *span = self.span;
                if let Some(n) = self.name(var, locals) {
                    *var = n;
                }
                self.expr(value, locals);
            }
            Stmt::If {
                branches,
                otherwise,
                span,
            } => {
                *span = self.span;
                for b in branches {
                    self.expr(&mut b.condition, locals);
                    self.body(&mut b.body, locals);
                }
                if let Some(o) = otherwise {
                    self.body(o, locals);
                }
            }
            Stmt::Count {
                var,
                from,
                to,
                body,
                span,
            } => {
                *span = self.span;
                self.expr(from, locals);
                self.expr(to, locals);
                let mut inner = locals.clone();
                inner.insert(var.clone());
                self.body(body, &inner);
            }
            Stmt::Comment { .. }
            | Stmt::Order(_)
            | Stmt::Exit { .. }
            | Stmt::Cancel { .. }
            | Stmt::Modify { .. }
            | Stmt::Protect { .. }
            | Stmt::Resolve { .. }
            | Stmt::Notify { .. }
            | Stmt::StopEntries { .. }
            | Stmt::StopStrategy { .. }
            | Stmt::For { .. } => {}
        }
    }
}
