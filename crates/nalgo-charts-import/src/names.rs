//! Names for the translated text: Pine names in snake case, kept clear of keywords, built-in
//! functions, palette colors and each other.

use std::collections::HashSet;

use nalgo_charts_lang::catalog::FUNCTIONS;
use nalgo_charts_lang::compile::PALETTE;
use nalgo_charts_lang::parser::RESERVED;

// Words the indicator form and its items read in place, so a name never looks like one
const CONTEXTUAL: [&str; 32] = [
    "indicator",
    "overlay",
    "pane",
    "plot",
    "hline",
    "fill",
    "marker",
    "background",
    "use",
    "chart",
    "color",
    "width",
    "style",
    "opacity",
    "shape",
    "above",
    "below",
    "precision",
    "choices",
    "min",
    "max",
    "step",
    "every",
    "daily",
    "per",
    "version",
    "number",
    "percent",
    "bool",
    "text",
    "duration",
    "date",
];

/// The names taken in one translation.
#[derive(Clone, Debug, Default)]
pub(super) struct Names {
    taken: HashSet<String>,
}

impl Names {
    /// A fresh name close to `wanted`.
    pub(super) fn fresh(&mut self, wanted: &str) -> String {
        let base = snake(wanted);
        let mut name = if blocked(&base) {
            format!("{base}_v")
        } else {
            base.clone()
        };
        let mut n = 2;
        while self.taken.contains(&name) || blocked(&name) {
            name = format!("{base}_{n}");
            n += 1;
        }
        self.taken.insert(name.clone());
        name
    }
}

fn blocked(name: &str) -> bool {
    RESERVED.contains(&name)
        || CONTEXTUAL.contains(&name)
        || name == "time"
        || name == "instrument"
        || FUNCTIONS.iter().any(|f| f.name == name)
        || PALETTE.iter().any(|(n, _)| *n == name)
        || nalgo_charts_lang::catalog::BAR_FIELDS
            .iter()
            .any(|(f, _)| *f == name)
}

/// `fastLength` to `fast_length`; a name that would not start with a letter gets `v_` in front.
pub(super) fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut previous_lower = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            if previous_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            previous_lower = false;
        } else if c.is_ascii_alphanumeric() {
            out.push(c);
            previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        } else {
            if !out.ends_with('_') {
                out.push('_');
            }
            previous_lower = false;
        }
    }
    let trimmed = out.trim_matches('_').to_owned();
    let mut collapsed = String::with_capacity(trimmed.len());
    for c in trimmed.chars() {
        if c == '_' && collapsed.ends_with('_') {
            continue;
        }
        collapsed.push(c);
    }
    match collapsed.chars().next() {
        Some(c) if c.is_ascii_lowercase() => collapsed,
        Some(_) => format!("v_{collapsed}"),
        None => "value".to_owned(),
    }
}
