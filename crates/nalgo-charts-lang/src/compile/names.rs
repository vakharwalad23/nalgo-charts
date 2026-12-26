//! Names, vars, lets, fields of series and members, and history indexing.

use super::{Binding, Clock, Compiler, Lowered, Scope, Symbol};
use crate::catalog::BAR_FIELDS;
use crate::diag::Span;
use crate::ir::{BarField, Ex, NodeKind, Ty, Value};
use crate::tree::{Expr, ExprKind};

impl Compiler<'_> {
    /// The symbol a name stands for, through function parameters bound to names.
    pub(crate) fn resolve(&mut self, name: &str, scope: &Scope) -> Option<Symbol> {
        match scope.lookup(name) {
            Some(Binding::Alias(symbol)) => Some(*symbol),
            Some(_) => None,
            None => {
                let symbol = self.symbols.get(name).copied();
                if symbol.is_some() {
                    self.used.insert(name.to_owned());
                }
                symbol
            }
        }
    }

    pub(super) fn name(&mut self, name: &str, span: Span, scope: &Scope) -> Lowered {
        match scope.lookup(name) {
            Some(Binding::Value(l)) => return l.clone(),
            Some(Binding::Loop { slot, .. }) => {
                return Lowered::new(Ex::Loop(*slot), Ty::Instrument, Clock::dynamic());
            }
            Some(Binding::Counter { slot }) => {
                return Lowered::new(Ex::Loop(*slot), Ty::Number, Clock::dynamic());
            }
            Some(Binding::Alias(_)) | None => {}
        }
        let Some(symbol) = self.resolve(name, scope) else {
            if self.is_indicator()
                && let Some((_, color)) = super::PALETTE.iter().find(|(n, _)| *n == name)
            {
                return Lowered::constant(Value::Color(*color), Ty::Color);
            }
            self.unknown_name(name, span);
            return Lowered::any();
        };
        match symbol {
            Symbol::Input(i) => {
                let (value, ty) = self
                    .input_values
                    .get(i)
                    .cloned()
                    .unwrap_or((Value::Na, Ty::Any));
                Lowered::constant(value, ty)
            }
            Symbol::Instrument(i) => {
                Lowered::new(Ex::Instrument(i), Ty::Instrument, Clock::default())
            }
            Symbol::Universe(u) => Lowered::new(
                Ex::Members {
                    universe: u,
                    pick: crate::ir::Pick::All,
                },
                Ty::Members(u),
                Clock::dynamic(),
            ),
            Symbol::Series(_) => {
                self.error(
                    "needs_field",
                    format!("`{name}` is a series; read one of its fields, such as {name}.close"),
                    span,
                );
                Lowered::any()
            }
            Symbol::Let(item) => self.let_value(name, item, span, scope),
            Symbol::Define(_) => {
                self.error(
                    "not_a_value",
                    format!("`{name}` is a function; call it as {name}(...)"),
                    span,
                );
                Lowered::any()
            }
            Symbol::Var(v) => self.var_value(name, v, None, span, scope),
            Symbol::Leg(_) | Symbol::Group(_) => {
                self.error(
                    "not_a_value",
                    format!(
                        "`{name}` is {}; read it with a function such as qty({name}), pnl({name}) or is_open({name})",
                        symbol.kind()
                    ),
                    span,
                );
                Lowered::any()
            }
            Symbol::Indicator(_) => {
                self.error(
                    "not_a_value",
                    format!(
                        "`{name}` is a used indicator; read a plot as {name}(bars).plot(\"TITLE\")"
                    ),
                    span,
                );
                Lowered::any()
            }
        }
    }

    fn var_value(
        &mut self,
        name: &str,
        v: usize,
        of: Option<Ex>,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let Some(def) = self.vars.get(v) else {
            return Lowered::any();
        };
        let (ty, per) = (def.ty, def.per);
        let ex = match (per, of) {
            (Some(_), Some(member)) => Ex::VarOf(v, Box::new(member)),
            (Some(u), None) if !scope.binds(u) => {
                let universe = self
                    .universes
                    .get(u)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                self.error(
                    "var_needs_member",
                    format!("`{name}` is kept per member of {universe}; read it inside a loop over {universe} or as {name}[member]"),
                    span,
                );
                return Lowered::any();
            }
            (_, _) => Ex::Var(v),
        };
        Lowered::new(ex, ty, Clock::dynamic())
    }

    fn let_value(&mut self, name: &str, item: usize, span: Span, scope: &Scope) -> Lowered {
        if self.let_stack.iter().any(|n| n == name) {
            self.error(
                "cyclic_definition",
                format!("`{name}` is defined in terms of itself"),
                span,
            );
            return Lowered::any();
        }
        let tree = self.tree;
        let Some(crate::tree::Item::Let { value, .. }) = tree.items.get(item) else {
            return Lowered::any();
        };
        self.let_stack.push(name.to_owned());
        let lowered = self.lower(value, &scope.top_level());
        self.let_stack.pop();
        lowered
    }

    pub(super) fn field(
        &mut self,
        target: &Expr,
        field: &str,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        if let ExprKind::Name { name } = &target.kind
            && let Some(Symbol::Series(s)) = self.resolve(name, scope)
        {
            return self.series_field(s, field, 0, span, scope);
        }
        let base = self.lower(target, scope);
        if base.ty == Ty::Any {
            return Lowered::any();
        }
        if base.ty == Ty::Record
            && let Ex::Node { node, .. } = base.ex
        {
            if let Some(output) = base.fields.iter().position(|f| *f == field) {
                let mut out = base.clone();
                out.ex = Ex::Node { node, output };
                out.ty = Ty::Number;
                out.fields = &[];
                return out;
            }
            self.error(
                "unknown_field",
                format!(
                    "no field `{field}`; the fields are {}",
                    base.fields.join(", ")
                ),
                span,
            );
            return Lowered::any();
        }
        self.error(
            "unknown_field",
            format!("{} has no field `{field}`", base.ty.name()),
            span,
        );
        Lowered::any()
    }

    pub(crate) fn series_field(
        &mut self,
        s: usize,
        field: &str,
        back: usize,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        let Some(bar_field) = BarField::parse(field) else {
            let names: Vec<&str> = BAR_FIELDS.iter().map(|(n, _)| *n).collect();
            self.error(
                "unknown_field",
                format!(
                    "a series has no field `{field}`; the fields are {}",
                    names.join(", ")
                ),
                span,
            );
            return Lowered::any();
        };
        let mut clock = Clock::default();
        clock.series.insert(s);
        if let Some(u) = self.series_universe.get(s).copied().flatten() {
            if !self.require_member(u, s, span, scope) {
                return Lowered::any();
            }
            clock.universes.insert(u);
        }
        if let Some(def) = self.series.get_mut(s) {
            def.keep = def.keep.max(back + 1);
        }
        let ty = if bar_field == BarField::Time {
            Ty::Time
        } else {
            Ty::Number
        };
        let mut out = Lowered::new(
            Ex::Field {
                series: s,
                field: bar_field,
                back,
            },
            ty,
            clock,
        );
        out.ready = back + 1;
        out.settle = back + 1;
        out
    }

    /// Whether the scope has a current member of `universe`, reporting when it does not.
    pub(crate) fn require_member(
        &mut self,
        universe: usize,
        series: usize,
        span: Span,
        scope: &Scope,
    ) -> bool {
        if scope.binds(universe) {
            return true;
        }
        let u = self
            .universes
            .get(universe)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        let s = self
            .series
            .get(series)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        self.error(
            "universe_outside_loop",
            format!("`{s}` has one series per member of {u}; read it inside `for x in {u}`, in a ranking `by:`, or in `on bar {s}`"),
            span,
        );
        false
    }

    pub(super) fn index(
        &mut self,
        target: &Expr,
        offset: &Expr,
        span: Span,
        scope: &Scope,
    ) -> Lowered {
        if let ExprKind::Name { name } = &target.kind {
            match self.resolve(name, scope) {
                Some(Symbol::Var(v)) if self.vars.get(v).is_some_and(|d| d.per.is_some()) => {
                    let member = self.instrument_arg(offset, scope);
                    return self.var_value(name, v, Some(member), span, scope);
                }
                Some(symbol @ (Symbol::Leg(_) | Symbol::Group(_))) => {
                    self.error(
                        "not_a_value",
                        format!(
                            "`{name}` is {}; read it with a function such as qty({name}[x])",
                            symbol.kind()
                        ),
                        span,
                    );
                    return Lowered::any();
                }
                _ => {}
            }
        }
        if let Some(dynamic) = self.counted_index(target, offset, span, scope) {
            return dynamic;
        }
        let Some(n) = self.const_count(offset, "the bars back", 0, self.limits.history) else {
            return Lowered::any();
        };
        let base = self.lower(target, scope);
        if n == 0 || base.ty == Ty::Any {
            return base;
        }
        if let Ex::Field {
            series,
            field,
            back,
        } = base.ex
        {
            let name = BAR_FIELDS
                .iter()
                .find(|(f, _)| BarField::parse(f) == Some(field))
                .map_or("close", |(f, _)| *f);
            return self.series_field(series, name, back + n, span, scope);
        }
        if base.ty == Ty::Record {
            self.error(
                "needs_field",
                "pick a field before reading history, such as macd(x).hist[1]",
                span,
            );
            return Lowered::any();
        }
        if base.clock.dynamic || base.clock.series.is_empty() {
            self.error(
                "needs_series",
                "x[n] reads history, so x must come from a series; keep other values in a var",
                span,
            );
            return Lowered::any();
        }
        let ty = base.ty;
        self.node(NodeKind::History(n), vec![base], None, ty, &[], span)
    }
}
