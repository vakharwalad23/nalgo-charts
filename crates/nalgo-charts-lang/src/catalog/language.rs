//! The whole language as data, for editors (completion, the function palette, hover help) and
//! the reference page: declarations, events, statements, types, functions, bar fields and diagnostics.

use serde::Serialize;

use super::codes::{DIAGNOSTICS, DiagnosticCode};
use super::functions::shared_functions;
use super::{BAR_FIELDS, Category, FnSpec, ParamKind, Returns, reference_text};
use crate::compile::Limits;
use crate::tree::{LANGUAGE, TypeName};

/// One construct: how it is written and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SyntaxEntry {
    /// The form as written, with placeholders in capitals.
    pub syntax: &'static str,
    /// What it does.
    pub doc: &'static str,
}

/// A function parameter.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParamView {
    /// Name, usable as a named argument.
    pub name: &'static str,
    /// What it accepts.
    pub kind: ParamKind,
    /// Default when omitted.
    pub default: Option<String>,
    /// Allowed texts.
    pub choices: Vec<&'static str>,
}

/// A built-in function.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FunctionView {
    /// Name.
    pub name: &'static str,
    /// Group in the palette.
    pub category: Category,
    /// Parameters in order.
    pub params: Vec<ParamView>,
    /// Whether it takes any number of arguments.
    pub variadic: bool,
    /// What it returns: number, percent, bool, time, date, instrument, universe, same as the
    /// first argument, or the fields of a record.
    pub returns: String,
    /// Whether it keeps state across bars (an indicator).
    pub stateful: bool,
    /// Bars before its value stops being na.
    pub warmup: &'static str,
    /// What it computes.
    pub doc: &'static str,
    /// A call as written.
    pub example: &'static str,
    /// The signature as written: `ema(x, n)`.
    pub signature: String,
}

/// The language catalog.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LanguageCatalog {
    /// Language version.
    pub language: &'static str,
    /// Words that cannot be names.
    pub keywords: Vec<&'static str>,
    /// Top-level declarations.
    pub declarations: Vec<SyntaxEntry>,
    /// Rule events after `on`.
    pub events: Vec<SyntaxEntry>,
    /// Statements inside rules.
    pub statements: Vec<SyntaxEntry>,
    /// Order sizes, prices and options.
    #[cfg(feature = "strategy")]
    pub order_options: Vec<SyntaxEntry>,
    /// Entries of the `schedule` block.
    #[cfg(feature = "strategy")]
    pub schedule: Vec<SyntaxEntry>,
    /// Entries of the `risk` block.
    #[cfg(feature = "strategy")]
    pub risk: Vec<SyntaxEntry>,
    /// Items of the indicator form.
    pub indicator: Vec<SyntaxEntry>,
    /// Exit reasons for `on exit ... reason`.
    #[cfg(feature = "strategy")]
    pub exit_reasons: Vec<&'static str>,
    /// Var types.
    pub types: Vec<&'static str>,
    /// Fields of a series bar.
    pub bar_fields: Vec<SyntaxEntry>,
    /// Built-in functions.
    pub functions: Vec<FunctionView>,
    /// Every diagnostic code.
    pub diagnostics: Vec<DiagnosticCode>,
    /// Limits the checker enforces.
    pub limits: Limits,
}

pub(super) const fn s(syntax: &'static str, doc: &'static str) -> SyntaxEntry {
    SyntaxEntry {
        syntax,
        doc: reference_text(doc),
    }
}

#[rustfmt::skip]
const DECLARATIONS: &[SyntaxEntry] = &[
    s("description \"TEXT\"", "What the script does, shown with it."),
    s("input NAME = DEFAULT [min A] [max B] [step C] [choices \"a\", \"b\"]", "A value a run can change."),
    s("let NAME = EXPR", "A named value, recomputed when used."),
    s("define NAME(A, B) = EXPR", "A function of your own."),
    s("var NAME [: TYPE] = INITIAL [daily]", "A value remembered between rules; daily resets at each open."),
    s("on EVENT [when CONDITION] ... end", "A rule: statements run when the event happens and the guard holds."),
];

#[rustfmt::skip]
const EVENTS: &[SyntaxEntry] = &[
    s("bar SERIES", "A bar of the series closed."),
];

#[rustfmt::skip]
const STATEMENTS: &[SyntaxEntry] = &[
    s("set VAR = EXPR", "Change a var."),
    s("if CONDITION then ... [elif CONDITION then ...] [else ...] end", "Choose between bodies."),
    s("for NAME in A to B ... end", "Run the body once per whole number from A to B, both included; A and B are constants or inputs."),
];

#[rustfmt::skip]
const INDICATOR: &[SyntaxEntry] = &[
    s("indicator \"NAME\"", "First line of an indicator; `chart` is the chart's series."),
    s("overlay | pane", "Draw on the price pane or in a pane of its own (pane when absent)."),
    s("series NAME = chart every TIMEFRAME", "Bars of the chart's instrument at a longer timeframe, a whole multiple of the chart's."),
    s("input NAME = #rrggbb", "A color the user can change."),
    s("plot EXPR \"TITLE\" [color COLOR] [width 1-4] [style line|step|histogram|columns|circles|area|crosses] [precision N]", "Draw a value on every bar; na leaves a gap."),
    s("hline VALUE \"TITLE\" [color COLOR] [style solid|dashed|dotted]", "A horizontal line at a constant or input."),
    s("fill EDGE, EDGE [color COLOR] [opacity P%]", "Shade between two plots or lines (by title) or values."),
    s("marker CONDITION \"TEXT\" [shape triangle_up|triangle_down|circle|square|cross|label] [at above|below|value EXPR] [color COLOR]", "Mark the bars where the condition holds."),
    s("background CONDITION [color COLOR] [opacity P%]", "Tint the bars where the condition holds."),
    s("#rrggbb | gold | blue | purple | orange | teal | grey | green | red", "Colors; a color can come from an if expression."),
];

fn returns(r: Returns) -> String {
    match r {
        Returns::Number => "number".to_owned(),
        Returns::Percent => "percent".to_owned(),
        Returns::Bool => "bool".to_owned(),
        Returns::Time => "time".to_owned(),
        Returns::Date => "date".to_owned(),
        #[cfg(feature = "strategy")]
        Returns::Instrument => "instrument".to_owned(),
        Returns::SameAsFirst => "same as the first argument".to_owned(),
        #[cfg(feature = "strategy")]
        Returns::Universe => "universe".to_owned(),
        Returns::Record(fields) => format!("record: {}", fields.join(", ")),
    }
}

pub(super) fn function(f: &FnSpec) -> FunctionView {
    let params: Vec<ParamView> = f
        .params
        .iter()
        .map(|p| ParamView {
            name: p.name,
            kind: p.kind,
            default: p
                .default
                .map(crate::printer::number)
                .or(p.default_text.map(|t| format!("\"{t}\""))),
            choices: p.choices.to_vec(),
        })
        .collect();
    let mut names: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            if p.can_omit() {
                format!("[{}]", p.name)
            } else {
                p.name.to_owned()
            }
        })
        .collect();
    if f.variadic {
        names.push("...".to_owned());
    }
    FunctionView {
        name: f.name,
        category: f.category,
        params,
        variadic: f.variadic,
        returns: returns(f.returns),
        stateful: f.stateful,
        warmup: f.warmup,
        doc: f.doc,
        example: f.example,
        signature: format!("{}({})", f.name, names.join(", ")),
    }
}

/// The catalog of the indicator language with the given checker limits.
pub fn indicator_language(limits: &Limits) -> LanguageCatalog {
    shared_language(limits)
}

// Naming a market is for strategies; an indicator has only its chart's
fn of_the_chart(f: &FnSpec) -> FnSpec {
    #[cfg(feature = "strategy")]
    if f.params.iter().any(|p| p.kind == ParamKind::Instrument) {
        return FnSpec { params: &[], ..*f };
    }
    *f
}

/// What every script can use.
pub(super) fn shared_language(limits: &Limits) -> LanguageCatalog {
    LanguageCatalog {
        language: LANGUAGE,
        keywords: crate::parser::RESERVED.to_vec(),
        declarations: DECLARATIONS.to_vec(),
        events: EVENTS.to_vec(),
        statements: STATEMENTS.to_vec(),
        #[cfg(feature = "strategy")]
        order_options: Vec::new(),
        #[cfg(feature = "strategy")]
        schedule: Vec::new(),
        #[cfg(feature = "strategy")]
        risk: Vec::new(),
        indicator: INDICATOR.to_vec(),
        #[cfg(feature = "strategy")]
        exit_reasons: Vec::new(),
        types: TypeName::SHARED.iter().map(|t| t.word()).collect(),
        bar_fields: BAR_FIELDS.iter().map(|(n, d)| s(n, d)).collect(),
        functions: shared_functions()
            .map(|f| function(&of_the_chart(f)))
            .collect(),
        diagnostics: DIAGNOSTICS.to_vec(),
        limits: limits.clone(),
    }
}
