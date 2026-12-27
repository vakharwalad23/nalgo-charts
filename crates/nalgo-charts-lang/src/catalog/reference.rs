//! The generated half of the language reference page: every construct, function, bar field
//! and diagnostic as Markdown, so the page cannot drift from the checker.

use std::fmt::Write;

use super::language::{FunctionView, LanguageCatalog, SyntaxEntry};
use super::{Category, ParamKind};
use crate::diag::Severity;

/// Marks the start of the generated part of `docs/language.md`.
pub const REFERENCE_START: &str = "<!-- reference:start (generated from the catalog) -->";
/// Marks its end.
pub const REFERENCE_END: &str = "<!-- reference:end -->";

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn table(out: &mut String, title: &str, entries: &[SyntaxEntry]) {
    if entries.is_empty() {
        return;
    }
    let _ = writeln!(out, "### {title}\n\n| Form | Meaning |\n|---|---|");
    for e in entries {
        let _ = writeln!(out, "| `{}` | {} |", cell(e.syntax), cell(e.doc));
    }
    out.push('\n');
}

fn category(c: Category) -> &'static str {
    match c {
        Category::MovingAverages => "Moving averages",
        Category::Oscillators => "Oscillators",
        Category::Volatility => "Volatility and bands",
        Category::Trend => "Trend",
        Category::Volume => "Volume",
        Category::Levels => "Session levels and pivots",
        Category::Candles => "Candles",
        Category::SeriesOps => "Series operations",
        Category::Math => "Math",
        #[cfg(feature = "strategy")]
        Category::Market => "Market",
        #[cfg(feature = "strategy")]
        Category::Options => "Options and contracts",
        Category::Time => "Time and calendar",
        #[cfg(feature = "strategy")]
        Category::Positions => "Positions and P&L",
        #[cfg(feature = "strategy")]
        Category::Universes => "Universes and ranking",
    }
}

fn kind(k: ParamKind) -> &'static str {
    match k {
        ParamKind::Numeric => "number",
        ParamKind::Bool => "bool",
        ParamKind::Length => "bars",
        ParamKind::Constant => "constant",
        ParamKind::Choice => "choice",
        ParamKind::Duration => "duration",
        ParamKind::Series => "series",
        #[cfg(feature = "strategy")]
        ParamKind::Instrument => "instrument",
        #[cfg(feature = "strategy")]
        ParamKind::Leg => "leg",
        #[cfg(feature = "strategy")]
        ParamKind::LegOrGroup => "leg or group",
        #[cfg(feature = "strategy")]
        ParamKind::Group => "group",
        #[cfg(feature = "strategy")]
        ParamKind::Universe => "universe",
        ParamKind::Any => "any",
    }
}

fn params(f: &FunctionView) -> String {
    let parts: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            let mut s = format!("{}: {}", p.name, kind(p.kind));
            if let Some(d) = &p.default {
                let _ = write!(s, " = {d}");
            }
            if !p.choices.is_empty() {
                let _ = write!(s, " ({})", p.choices.join(", "));
            }
            s
        })
        .collect();
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("; ")
    }
}

/// The generated reference, between its markers.
pub fn reference_markdown(c: &LanguageCatalog) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{REFERENCE_START}\n");
    let _ = writeln!(out, "## Reference ({})\n", c.language);
    table(&mut out, "Declarations", &c.declarations);
    table(&mut out, "Events", &c.events);
    table(&mut out, "Statements", &c.statements);
    #[cfg(feature = "strategy")]
    table(
        &mut out,
        "Order sizes, prices and options",
        &c.order_options,
    );
    #[cfg(feature = "strategy")]
    table(&mut out, "Schedule entries", &c.schedule);
    #[cfg(feature = "strategy")]
    table(&mut out, "Risk entries", &c.risk);
    table(&mut out, "Indicator items", &c.indicator);
    table(&mut out, "Bar fields", &c.bar_fields);
    let words = |list: &[&str]| {
        let quoted: Vec<String> = list.iter().map(|k| format!("`{k}`")).collect();
        quoted.join(", ")
    };
    let _ = writeln!(
        out,
        "### Words\n\nReserved words (not usable as names): {}.\n",
        words(&c.keywords)
    );
    #[cfg(feature = "strategy")]
    if !c.exit_reasons.is_empty() {
        let _ = writeln!(out, "Exit reasons: {}.\n", words(&c.exit_reasons));
    }
    let _ = writeln!(out, "Var types: {}.\n", words(&c.types));
    let _ = writeln!(out, "### Functions\n");
    let mut groups: Vec<Category> = Vec::new();
    for f in &c.functions {
        if !groups.contains(&f.category) {
            groups.push(f.category);
        }
    }
    for g in groups {
        let _ = writeln!(
            out,
            "#### {}\n\n| Function | Parameters | Returns | Warm-up | Meaning | Example |\n|---|---|---|---|---|---|",
            category(g)
        );
        for f in c.functions.iter().filter(|f| f.category == g) {
            let _ = writeln!(
                out,
                "| `{}` | {} | {} | {} | {} | `{}` |",
                cell(&f.signature),
                cell(&params(f)),
                cell(&f.returns),
                cell(if f.warmup.is_empty() { "-" } else { f.warmup }),
                cell(f.doc),
                cell(f.example)
            );
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "### Diagnostics\n\n| Code | Severity | Meaning |\n|---|---|---|"
    );
    for d in &c.diagnostics {
        let sev = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let _ = writeln!(out, "| `{}` | {sev} | {} |", d.code, cell(d.doc));
    }
    let l = &c.limits;
    let _ = writeln!(
        out,
        "\n### Limits\n\n| Limit | Value |\n|---|---|\n| Source text | {} bytes |\n| Rules | {} |\n| Series | {} |\n| Bars of history one expression reads | {} |\n| Values in the stored tree | {} |\n| Inputs | {} |\n| Vars | {} |\n| Plots, lines, fills, markers and backgrounds | {} |\n| Passes of one loop | {} |\n",
        l.source_bytes,
        l.rules,
        l.series,
        l.history,
        l.tree_nodes,
        l.inputs,
        l.vars,
        l.plots,
        l.loop_iterations
    );
    let _ = writeln!(out, "{REFERENCE_END}");
    out
}

// The page is built from the reference texts, which only the `docs` feature keeps
#[cfg(all(test, feature = "docs"))]
mod tests {
    use super::*;
    use crate::compile::Limits;

    fn doc_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/language.md")
    }

    // WRITE_REFERENCE=1 rewrites the generated part in place
    #[test]
    fn the_reference_page_matches_the_catalog() {
        let generated = reference_markdown(&super::super::indicator_language(&Limits::default()));
        let path = doc_path();
        let page = std::fs::read_to_string(&path).unwrap_or_default();
        let (Some(start), Some(end)) = (page.find(REFERENCE_START), page.find(REFERENCE_END))
        else {
            panic!("docs/language.md lacks the reference markers");
        };
        let current = &page[start..end + REFERENCE_END.len() + 1];
        if current != generated {
            if std::env::var("WRITE_REFERENCE").is_ok() {
                let next = format!(
                    "{}{generated}{}",
                    &page[..start],
                    &page[end + REFERENCE_END.len() + 1..]
                );
                std::fs::write(&path, next).unwrap_or_default();
                return;
            }
            panic!("the reference in docs/language.md is stale; rerun with WRITE_REFERENCE=1");
        }
        assert!(generated.is_ascii());
    }

    #[test]
    fn every_example_on_the_reference_page_checks_without_errors() {
        let mut page = std::fs::read_to_string(doc_path()).unwrap_or_default();
        let original = page.clone();
        let mut count = 0;
        for block in original.split("```nsl\n").skip(1) {
            let text = block.split("```").next().unwrap_or_default();
            let (tree, compiled) = crate::compile::check_text(
                text,
                &crate::compile::InputValues::new(),
                &Limits::default(),
            );
            let errors: Vec<_> = compiled
                .diagnostics
                .0
                .iter()
                .filter(|d| d.is_error())
                .collect();
            assert!(errors.is_empty(), "{errors:?} in\n{text}");
            let printed = crate::printer::print(&tree.unwrap_or_else(|| panic!("{text}")));
            if printed != text && std::env::var("WRITE_REFERENCE").is_ok() {
                page = page.replacen(text, &printed, 1);
            } else {
                assert_eq!(printed, text, "examples are written in canonical layout");
            }
            count += 1;
        }
        if page != original {
            std::fs::write(doc_path(), page).unwrap_or_default();
        }
        assert!(count >= 5, "{count} examples");
    }
}
