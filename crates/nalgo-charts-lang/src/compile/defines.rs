//! Calls of the functions a script defines.

use super::{Binding, Compiler, Lowered, Scope};
use crate::diag::Span;
use crate::tree::{Expr, ExprKind, Item, NamedArg};

impl Compiler<'_> {
    pub(super) fn define_call(
        &mut self,
        name: &str,
        item: usize,
        args: &[Expr],
        named: &[NamedArg],
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let tree = self.tree;
        let Some(Item::Define { params, body, .. }) = tree.items.get(item) else {
            return Lowered::any();
        };
        if !named.is_empty() {
            self.error(
                "unknown_argument",
                format!("`{name}` takes its arguments in order, without names"),
                span,
            );
            return Lowered::any();
        }
        if args.len() != params.len() {
            self.error(
                "wrong_argument_count",
                format!(
                    "`{name}` takes {} arguments, given {}",
                    params.len(),
                    args.len()
                ),
                span,
            );
            return Lowered::any();
        }
        if self.define_stack.iter().any(|n| n == name) {
            self.error(
                "recursive_define",
                format!("`{name}` calls itself; functions cannot recurse"),
                span,
            );
            return Lowered::any();
        }
        let mut locals = Vec::with_capacity(params.len());
        for (param, arg) in params.iter().zip(args) {
            let alias = match &arg.kind {
                ExprKind::Name { name }
                    if scope.lookup(name).is_none()
                        || matches!(scope.lookup(name), Some(Binding::Alias(_))) =>
                {
                    self.resolve(name, scope).filter(|s| s.is_passed_by_name())
                }
                _ => None,
            };
            let binding = match alias {
                Some(symbol) => Binding::Alias(symbol),
                None => Binding::Value(self.lower(arg, scope)),
            };
            locals.push((param.clone(), binding));
        }
        let mut inner = scope.top_level();
        inner.locals = locals;
        self.define_stack.push(name.to_owned());
        let out = self.lower(body, &inner);
        self.define_stack.pop();
        out
    }
}
