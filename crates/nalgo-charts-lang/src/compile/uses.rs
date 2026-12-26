//! Strategies reading a saved indicator: `use indicator "NAME" version N as ALIAS`, called as
//! `ALIAS(series).plot("TITLE")` or `ALIAS(series).marker("TEXT")`.

use super::{Compiler, Lowered, Scope, Symbol};
use crate::diag::Span;
use crate::tree::{Expr, ExprKind, NamedArg};

impl Compiler<'_> {
    pub(crate) fn indicator_call(
        &mut self,
        name: &str,
        _item: usize,
        _args: &[Expr],
        _named: &[NamedArg],
        span: Span,
        _scope: &Scope,
    ) -> Lowered {
        self.error(
            "needs_plot",
            format!("read one plot of `{name}`: {name}(bars).plot(\"TITLE\")"),
            span,
        );
        Lowered::any()
    }

    pub(crate) fn method(
        &mut self,
        target: &Expr,
        name: &str,
        args: &[Expr],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let alias = match &target.kind {
            ExprKind::Call { name: alias, .. }
                if matches!(self.resolve(alias, scope), Some(Symbol::Indicator(_))) =>
            {
                alias.clone()
            }
            _ => {
                self.lower(target, scope);
                self.error(
                    "unknown_method",
                    format!("`.{name}(...)` reads a plot or marker of a used indicator"),
                    span,
                );
                return Lowered::any();
            }
        };
        let markers = match name {
            "plot" => false,
            "marker" => true,
            _ => {
                self.error(
                    "unknown_method",
                    format!(
                        "a used indicator has .plot(\"TITLE\") and .marker(\"TEXT\"), not .{name}"
                    ),
                    span,
                );
                return Lowered::any();
            }
        };
        let [arg] = args else {
            self.error(
                "wrong_argument_count",
                format!(".{name} takes one title in quotes"),
                span,
            );
            return Lowered::any();
        };
        let ExprKind::Text { value: title } = &arg.kind else {
            self.error(
                "wrong_argument_count",
                format!(".{name} takes one title in quotes"),
                arg.span,
            );
            return Lowered::any();
        };
        let found =
            super::super::uses::call_key(target).and_then(|k| self.strategy.instances.get(&k));
        let instance = match found {
            Some(Ok(instance)) => instance,
            Some(Err((code, message))) => {
                if !code.is_empty() {
                    let (code, message) = (*code, message.clone());
                    self.error(code, message, target.span);
                }
                return Lowered::any();
            }
            None => {
                self.error(
                    "unknown_indicator",
                    format!("the text of `{alias}` was not loaded for this check"),
                    span,
                );
                return Lowered::any();
            }
        };
        let list = if markers {
            &instance.markers
        } else {
            &instance.plots
        };
        let Some(let_name) = list
            .iter()
            .find(|(t, n)| t == title && !n.is_empty())
            .map(|(_, n)| n.clone())
        else {
            let titles: Vec<String> = list.iter().map(|(t, _)| format!("\"{t}\"")).collect();
            let what = if markers { "marker" } else { "plot or line" };
            let listed = if titles.is_empty() {
                "it has none".to_owned()
            } else {
                format!("it has {}", titles.join(", "))
            };
            self.error(
                "unknown_plot",
                format!("`{alias}` has no {what} \"{title}\"; {listed}"),
                arg.span,
            );
            return Lowered::any();
        };
        self.name(&let_name, span, scope)
    }
}
