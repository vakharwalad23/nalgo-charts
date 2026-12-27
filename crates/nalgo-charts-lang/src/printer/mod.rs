//! Tree to text in one fixed layout: two-space indentation, one statement and one order option
//! per line, a blank line between groups of items, and only the parentheses precedence needs.

mod expression;
mod items;
mod stmts;

pub use expression::{expr, number, time_text};
pub use items::{event_text, expiry_text, strike_text, timeframe_text};
pub use stmts::{spec_text, trail_text};

use std::fmt::Write as _;

use items::print_item;
use stmts::body;

use crate::tree::{Form, Item, Strategy};

/// Prints a strategy in the canonical layout.
pub fn print(strategy: &Strategy) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} {}", strategy.form.word(), quote(&strategy.name));
    let mut previous: Option<&'static str> = Some("strategy");
    let items = match strategy.form {
        Form::Strategy => with_product(&strategy.items),
        Form::Indicator => with_placement(&strategy.items),
    };
    let mut pending_comments: Vec<&str> = Vec::new();
    for item in &items {
        if let Item::Comment { text } = item {
            pending_comments.push(text);
            continue;
        }
        let group = group_of(item);
        let blank = match previous {
            Some(prev) => {
                !(prev == "strategy" && group == "header")
                    && (prev != group || matches!(group, "block" | "rule"))
            }
            None => false,
        };
        if blank {
            out.push('\n');
        }
        for text in pending_comments.drain(..) {
            comment(&mut out, 0, text);
        }
        print_item(&mut out, item);
        previous = Some(group);
    }
    if !pending_comments.is_empty() {
        out.push('\n');
        for text in pending_comments {
            comment(&mut out, 0, text);
        }
    }
    out
}

/// The items with the default product written out when the strategy names none, so the text
/// shows the product every order trades.
fn with_product(items: &[Item]) -> Vec<Item> {
    let product = Item::Product {
        product: crate::tree::Product::Intraday,
        span: crate::diag::Span::default(),
    };
    with_default(items, |i| matches!(i, Item::Product { .. }), product)
}

/// The items with the default placement written out when the indicator names none, so the
/// text shows where it draws.
fn with_placement(items: &[Item]) -> Vec<Item> {
    let placement = Item::Placement {
        placement: crate::tree::Placement::default(),
        span: crate::diag::Span::default(),
    };
    with_default(items, |i| matches!(i, Item::Placement { .. }), placement)
}

/// The items with `default` after the leading header lines when no item is `present`.
fn with_default(items: &[Item], present: fn(&Item) -> bool, default: Item) -> Vec<Item> {
    let mut items = items.to_vec();
    if !items.iter().any(present) {
        let at = items
            .iter()
            .position(|i| !matches!(group_of(i), "header" | "comment"))
            .unwrap_or(items.len());
        // Comments right above the first body item belong to it, so the default goes before them
        let at = items[..at]
            .iter()
            .rposition(|i| group_of(i) == "header")
            .map_or(0, |last| last + 1);
        items.insert(at, default);
    }
    items
}

fn group_of(item: &Item) -> &'static str {
    match item {
        Item::Comment { .. } => "comment",
        Item::Description { .. }
        | Item::Capital { .. }
        | Item::Product { .. }
        | Item::Placement { .. } => "header",
        Item::UseIndicator { .. } => "use",
        Item::Input(_) => "input",
        Item::Instrument { .. }
        | Item::Future { .. }
        | Item::Option { .. }
        | Item::Universe { .. } => "instrument",
        Item::Series { .. } => "series",
        Item::Let { .. } | Item::Define { .. } => "let",
        Item::Var(_) => "var",
        Item::Schedule { .. } | Item::Risk { .. } => "block",
        Item::Rule(_) => "rule",
        Item::Plot(_) | Item::Hline(_) | Item::Fill(_) | Item::Marker(_) | Item::Background(_) => {
            "plot"
        }
    }
}

fn comment(out: &mut String, indent: usize, text: &str) {
    pad(out, indent);
    if text.is_empty() {
        out.push_str("#\n");
    } else {
        let _ = writeln!(out, "# {text}");
    }
}

fn pad(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

/// A string literal with escapes.
pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
