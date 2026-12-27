//! Tree to text in one fixed layout: two-space indentation, one statement and one option
//! per line, a blank line between groups of items, and only the parentheses precedence needs.

mod expression;
mod items;
#[cfg(feature = "strategy")]
mod market;
#[cfg(feature = "strategy")]
mod orders;
mod stmts;

pub use expression::{expr, number, time_text};
pub use items::{event_text, timeframe_text};
#[cfg(feature = "strategy")]
pub use market::{expiry_text, strike_text};
#[cfg(feature = "strategy")]
pub use orders::{spec_text, trail_text};

use std::fmt::Write as _;

use items::print_item;
use stmts::body;

use crate::tree::{Form, Item, Script};

/// Prints a script in the canonical layout.
pub fn print(script: &Script) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} {}", script.form.word(), quote(&script.name));
    let mut previous: Option<&'static str> = Some("first line");
    let items = match script.form {
        #[cfg(feature = "strategy")]
        Form::Strategy => with_product(&script.items),
        Form::Indicator => with_placement(&script.items),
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
                !(prev == "first line" && group == "header")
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
#[cfg(feature = "strategy")]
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
        Item::Description { .. } | Item::Placement { .. } => "header",
        Item::Input(_) => "input",
        Item::Series { .. } => "series",
        Item::Let { .. } | Item::Define { .. } => "let",
        Item::Var(_) => "var",
        Item::Rule(_) => "rule",
        Item::Plot(_) | Item::Hline(_) | Item::Fill(_) | Item::Marker(_) | Item::Background(_) => {
            "plot"
        }
        #[cfg(feature = "strategy")]
        Item::Capital { .. } | Item::Product { .. } => "header",
        #[cfg(feature = "strategy")]
        Item::UseIndicator { .. } => "use",
        #[cfg(feature = "strategy")]
        Item::Instrument { .. }
        | Item::Future { .. }
        | Item::Option { .. }
        | Item::Universe { .. } => "instrument",
        #[cfg(feature = "strategy")]
        Item::Schedule { .. } | Item::Risk { .. } => "block",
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
