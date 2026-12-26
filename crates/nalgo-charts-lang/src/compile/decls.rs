//! Declarations: names and symbols, name and date rules, and declared types.

use nalgo_charts_time::Date;

use super::{Compiler, Symbol, suggest};
use crate::catalog;
use crate::diag::Span;
use crate::ir::Ty;
use crate::parser::RESERVED;
use crate::tree::{Item, TypeName};

/// Longest name accepted.
const MAX_NAME: usize = 64;

/// Whether `name` is a valid identifier that is not a keyword.
pub(crate) fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    first_ok
        && name.len() <= MAX_NAME
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !RESERVED.contains(&name)
}

/// Whether `key` looks like an instrument key.
pub(super) fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 128 && key.chars().all(|c| c.is_ascii_graphic())
}

pub(crate) fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-');
    let mut next = || {
        parts
            .next()
            .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    };
    let year = next()?.parse().ok()?;
    let month = next()?.parse().ok()?;
    let day = next()?.parse().ok()?;
    Date::new(year, month, day).ok()
}

pub(crate) const fn ty_of(name: TypeName) -> Ty {
    match name {
        TypeName::Number => Ty::Number,
        TypeName::Percent => Ty::Percent,
        TypeName::Bool => Ty::Bool,
        TypeName::Time => Ty::Time,
        TypeName::Duration => Ty::Duration,
        TypeName::Date => Ty::Date,
        TypeName::Text => Ty::Text,
        TypeName::Instrument => Ty::Instrument,
    }
}

impl Compiler<'_> {
    /// Gives every declared name its symbol, so declarations may appear in any order.
    pub(crate) fn declare_names(&mut self) {
        let mut counts = [0usize; 5];
        let mut seen_once: Vec<&'static str> = Vec::new();
        let (mut rules, mut schedules, mut risks) = (0usize, 0usize, 0usize);
        let tree = self.tree;
        let items = &tree.items;
        if self.is_indicator() {
            // The chart series is declared before every other series, so it is series 0
            self.symbols.insert(
                super::CHART.to_owned(),
                Symbol::Series(bump(&mut counts[3])),
            );
            self.used.insert(super::CHART.to_owned());
        }
        for (index, item) in items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            self.check_form_item(item);
            let named = match item {
                Item::Input(i) => Some((&i.name, Symbol::Input(bump(&mut counts[0])), i.span)),
                Item::Instrument { name, span, .. }
                | Item::Future { name, span, .. }
                | Item::Option { name, span, .. } => {
                    Some((name, Symbol::Instrument(bump(&mut counts[1])), *span))
                }
                Item::Universe { name, span, .. } => {
                    Some((name, Symbol::Universe(bump(&mut counts[2])), *span))
                }
                Item::Series { name, span, .. } => {
                    Some((name, Symbol::Series(bump(&mut counts[3])), *span))
                }
                Item::Let { name, span, .. } => Some((name, Symbol::Let(index), *span)),
                Item::Define {
                    name, span, params, ..
                } => {
                    if catalog::lookup(name).is_some() {
                        self.error(
                            "shadows_builtin",
                            format!("`{name}` is a built-in function; pick another name"),
                            *span,
                        );
                    }
                    for (i, p) in params.iter().enumerate() {
                        if !valid_name(p) {
                            self.error(
                                "invalid_name",
                                format!("`{p}` cannot name a parameter"),
                                *span,
                            );
                        } else if params[..i].contains(p) {
                            self.error(
                                "duplicate_name",
                                format!("parameter `{p}` appears twice"),
                                *span,
                            );
                        }
                    }
                    Some((name, Symbol::Define(index), *span))
                }
                Item::Var(v) => Some((&v.name, Symbol::Var(bump(&mut counts[4])), v.span)),
                Item::Description { span, .. } => {
                    self.once(&mut seen_once, "description", *span);
                    None
                }
                Item::Capital { span, .. } => {
                    self.once(&mut seen_once, "capital", *span);
                    None
                }
                Item::Product { span, .. } => {
                    self.once(&mut seen_once, "product", *span);
                    None
                }
                Item::Schedule { span, .. } => {
                    schedules += 1;
                    if schedules > 1 {
                        self.error(
                            "duplicate_block",
                            "only one `schedule` block is allowed",
                            *span,
                        );
                    }
                    None
                }
                Item::Risk { span, .. } => {
                    risks += 1;
                    if risks > 1 {
                        self.error("duplicate_block", "only one `risk` block is allowed", *span);
                    }
                    None
                }
                Item::Rule(_) => {
                    rules += 1;
                    None
                }
                Item::Comment { .. }
                | Item::Placement { .. }
                | Item::Plot(_)
                | Item::Hline(_)
                | Item::Fill(_)
                | Item::Marker(_)
                | Item::Background(_) => None,
                Item::UseIndicator { alias, span, .. } => {
                    Some((alias, Symbol::Indicator(index), *span))
                }
            };
            if let Some((name, symbol, span)) = named {
                self.declare(name, symbol, span);
            }
            self.pop();
        }
        let limits = self.limits;
        for (count, limit, what) in [
            (counts[0], limits.inputs, "inputs"),
            (counts[1], limits.instruments, "instruments and selectors"),
            (counts[3], limits.series, "series"),
            (counts[4], limits.vars, "vars"),
            (rules, limits.rules, "rules"),
        ] {
            if count > limit {
                self.error(
                    "too_many",
                    format!("{count} {what}; at most {limit} are allowed"),
                    Span::default(),
                );
            }
        }
        if !valid_name_text(&self.tree.name) {
            let message = format!("the {} name must be 1 to 100 characters", self.form.word());
            self.error("invalid_name", message, self.tree.span);
        }
    }

    fn once(&mut self, seen: &mut Vec<&'static str>, what: &'static str, span: Span) {
        if seen.contains(&what) {
            self.error(
                "duplicate_setting",
                format!("`{what}` is given twice"),
                span,
            );
        }
        seen.push(what);
    }

    pub(crate) fn declare(&mut self, name: &str, symbol: Symbol, span: Span) {
        if RESERVED.contains(&name) {
            self.error(
                "reserved_word",
                format!("`{name}` is a keyword and cannot be used as a name"),
                span,
            );
        } else if !valid_name(name) {
            self.error(
                "invalid_name",
                format!(
                    "`{name}` cannot be a name: use lowercase letters, digits and _, not a keyword"
                ),
                span,
            );
        }
        if let Some(previous) = self.symbols.get(name) {
            let message = if self.is_indicator() && name == super::CHART {
                format!(
                    "`{name}` is the series of the chart the indicator is on; pick another name"
                )
            } else {
                format!("`{name}` is already {}", previous.kind())
            };
            self.error("duplicate_name", message, span);
            return;
        }
        self.symbols.insert(name.to_owned(), symbol);
    }

    pub(crate) fn unknown_name(&mut self, name: &str, span: Span) {
        let hint = suggest(name, self.symbols.keys().map(String::as_str))
            .map(|s| format!("; did you mean `{s}`?"))
            .unwrap_or_default();
        self.error(
            "unknown_name",
            format!("`{name}` is not declared{hint}"),
            span,
        );
    }
}

fn bump(counter: &mut usize) -> usize {
    let value = *counter;
    *counter += 1;
    value
}

fn valid_name_text(name: &str) -> bool {
    let length = name.chars().count();
    (1..=100).contains(&length) && !name.chars().any(char::is_control)
}
