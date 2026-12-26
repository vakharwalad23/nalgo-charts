//! Calls: arguments by position and name, and the dispatch to user functions, inputs, colors,
//! `request.security`, `ta.*` and math.

use super::ast::{Arg, E, Pos};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Val};

/// Arguments laid out by a signature's parameter names.
pub(super) struct Args<'a> {
    pub slots: Vec<Option<&'a E>>,
    /// Positional arguments given.
    pub positional: usize,
}

impl<'a> Args<'a> {
    /// Binds `args` to `names`; named arguments the signature lacks are ignored.
    pub(super) fn bind(args: &'a [Arg], names: &[&str]) -> Self {
        let mut slots = vec![None; names.len()];
        let mut positional = 0;
        for a in args {
            match &a.name {
                Some(n) => {
                    if let Some(i) = names.iter().position(|p| p == n) {
                        slots[i] = Some(&a.value);
                    }
                }
                None => {
                    if let Some(slot) = slots.get_mut(positional) {
                        *slot = Some(&a.value);
                    }
                    positional += 1;
                }
            }
        }
        Self { slots, positional }
    }

    /// The argument in slot `i`.
    pub(super) fn get(&self, i: usize) -> Option<&'a E> {
        self.slots.get(i).copied().flatten()
    }
}

/// Pine functions that only draw or alert, and why they are left out.
fn drawing(name: &str) -> Option<&'static str> {
    let prefixes = [
        (
            "line.",
            "drawing objects are not supported; use marker for per-bar shapes",
        ),
        (
            "label.",
            "drawing objects are not supported; use marker for per-bar shapes",
        ),
        (
            "box.",
            "drawing objects are not supported; use background or fill",
        ),
        ("table.", "tables are not supported"),
        ("linefill.", "drawing objects are not supported"),
        ("polyline.", "drawing objects are not supported"),
        ("array.", "arrays are not supported"),
        ("matrix.", "matrices are not supported"),
        ("map.", "maps are not supported"),
        ("str.", "text functions are not supported"),
        (
            "strategy",
            "strategy() scripts are written in the strategy language",
        ),
        ("alert", "alerts are set on the chart, not in the indicator"),
        ("log.", "logging is not supported"),
        ("runtime.", "runtime errors are not supported"),
        ("chart.point", "drawing objects are not supported"),
        (
            "request.",
            "only request.security on the chart's own symbol is supported",
        ),
        ("ticker.", "other symbols are not supported"),
        ("timeframe.", "timeframe functions are not supported"),
    ];
    if matches!(name, "barcolor" | "plotcandle" | "plotbar" | "plotarrow") {
        return Some("bar colors, candles and arrows have no counterpart; use marker or a plot");
    }
    prefixes
        .iter()
        .find(|(p, _)| name.starts_with(p))
        .map(|(_, m)| *m)
}

impl Mapper {
    pub(super) fn call(&mut self, name: &str, args: &[Arg], pos: Pos, cx: &Cx) -> TResult<Val> {
        if let Some(Sym::Func(def)) = self.lookup(name).cloned() {
            return self.call_user(&def, args, pos, cx);
        }
        if name == "input" || name.starts_with("input.") {
            if cx.htf.is_some() {
                return Err(Miss::new(
                    pos,
                    name,
                    "inputs are declared outside request.security",
                ));
            }
            return self.inline_input(name, args, pos).map(Val::One);
        }
        if name == "request.security" {
            return self.security(args, pos, cx);
        }
        if name.starts_with("color.") {
            return self.color_call(name, args, pos, cx).map(Val::One);
        }
        if name.starts_with("ta.") || name == "math.sum" {
            return self.ta(name, args, pos, cx);
        }
        if matches!(
            name,
            "plot" | "plotshape" | "plotchar" | "hline" | "fill" | "bgcolor"
        ) {
            return Err(Miss::new(
                pos,
                name,
                format!("{name} draws at the top level of the script only"),
            ));
        }
        if let Some(message) = drawing(name) {
            return Err(Miss::new(pos, name, message));
        }
        let mut values = Vec::with_capacity(args.len());
        for a in args {
            values.push(self.one(&a.value, cx)?);
        }
        if let Some(t) = self.math_call(name, &values, pos)? {
            return Ok(Val::One(t));
        }
        Err(Miss::new(pos, name, format!("`{name}` has no counterpart")))
    }

    /// The value of slot `i`, or an error naming the parameter.
    pub(super) fn arg(
        &mut self,
        a: &Args<'_>,
        i: usize,
        what: &str,
        pos: Pos,
        cx: &Cx,
    ) -> TResult<Tx> {
        match a.get(i) {
            Some(e) => self.one(e, cx),
            None => Err(Miss::new(
                pos,
                what,
                format!("`{what}` is missing an argument"),
            )),
        }
    }

    /// The value of slot `i`, or `default` when it is not given.
    pub(super) fn arg_or(&mut self, a: &Args<'_>, i: usize, default: Tx, cx: &Cx) -> TResult<Tx> {
        match a.get(i) {
            Some(e) => self.one(e, cx),
            None => Ok(default),
        }
    }
}

/// The constant name an expression is, such as `shape.circle`.
pub(super) fn word(e: Option<&E>) -> Option<&str> {
    match e.map(|e| &e.ex) {
        Some(super::ast::Ex::Name(n)) => Some(n.as_str()),
        _ => None,
    }
}
