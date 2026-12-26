//! Settings declarations: capital, product and vars.

use super::decls::ty_of;
use super::{Compiler, Scope, Symbol};
use crate::ir::{Ty, Value, VarDef};
use crate::tree::{Item, Var};

impl Compiler<'_> {
    /// Capital, product and vars.
    pub(crate) fn declare_settings(&mut self) {
        let tree = self.tree;
        let items = &tree.items;
        for (index, item) in items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Capital { value, span } => {
                    let l = self.lower(value, &Scope::default());
                    match (l.ty, l.value()) {
                        (Ty::Number, Some(Value::Num(n))) if *n > 0.0 => self.capital = Some(*n),
                        (Ty::Any, _) => {}
                        _ => self.error(
                            "capital_not_positive",
                            "capital must be a fixed amount above zero",
                            *span,
                        ),
                    }
                }
                Item::Product { product, .. } => self.product = *product,
                Item::Var(var) => self.declare_var(var),
                _ => {}
            }
            self.pop();
        }
    }

    fn declare_var(&mut self, var: &Var) {
        let per = var.per.as_ref().and_then(|name| {
            self.used.insert(name.clone());
            match self.symbols.get(name) {
                Some(Symbol::Universe(u)) => Some(*u),
                _ => {
                    self.error(
                        "not_a_universe",
                        format!("`per` names a universe; `{name}` is not one"),
                        var.span,
                    );
                    None
                }
            }
        });
        let l = self.lower(&var.initial, &Scope::default());
        let initial = match l.value() {
            Some(v) => v.clone(),
            None => {
                self.error(
                    "not_constant",
                    "the initial value of a var must be fixed",
                    var.initial.span,
                );
                Value::Na
            }
        };
        let ty = match (var.ty, l.ty) {
            (Some(declared), found) => {
                let ty = ty_of(declared);
                if !ty.accepts(found) && !(ty == Ty::Percent && l.is_zero()) {
                    self.error(
                        "type_mismatch",
                        format!(
                            "`{}` is {} but starts as {}",
                            var.name,
                            ty.name(),
                            found.name()
                        ),
                        var.initial.span,
                    );
                }
                ty
            }
            (None, Ty::Any) => {
                self.error(
                    "var_needs_type",
                    format!(
                        "`{}` starts as na, so give its type: var {}: number = na",
                        var.name, var.name
                    ),
                    var.span,
                );
                Ty::Any
            }
            (None, found) => found,
        };
        if matches!(ty, Ty::Members(_) | Ty::Record) {
            self.error("type_mismatch", "a var holds a single value", var.span);
        }
        self.vars.push(VarDef {
            name: var.name.clone(),
            ty,
            initial,
            daily: var.daily,
            per,
        });
    }
}
