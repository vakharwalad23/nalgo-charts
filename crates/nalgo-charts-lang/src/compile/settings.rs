//! Vars and the settings of a script.

use super::decls::ty_of;
use super::{Compiler, Scope};
use crate::ir::{Ty, Value, VarDef};
use crate::tree::{Item, Var};

impl Compiler<'_> {
    /// Vars and settings.
    pub(crate) fn declare_settings(&mut self) {
        let tree = self.tree;
        let items = &tree.items;
        for (index, item) in items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Var(var) => self.declare_var(var),
                #[cfg(feature = "strategy")]
                _ => self.strategy_setting(item),
                #[cfg(not(feature = "strategy"))]
                _ => {}
            }
            self.pop();
        }
    }

    fn declare_var(&mut self, var: &Var) {
        #[cfg(feature = "strategy")]
        let per = self.var_universe(var);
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
        if !ty.is_single() {
            self.error("type_mismatch", "a var holds a single value", var.span);
        }
        self.vars.push(VarDef {
            name: var.name.clone(),
            ty,
            initial,
            daily: var.daily,
            #[cfg(feature = "strategy")]
            per,
        });
    }
}
