//! Checks a tree and compiles it into a [`Program`]: names, types, units, series clocks, legs,
//! schedule, risk and limits, with every finding at its span and tree path.

mod blocks;
mod calls;
mod chart;
mod decls;
mod expr;
mod finish;
mod form;
mod inputs;
mod legs;
mod loops;
mod lowered;
mod markets;
mod names;
mod nodes;
mod order;
mod requirements;
mod sets;
mod settings;
mod stmt;
mod types;
mod uses;
mod warmup;

#[cfg(test)]
mod chart_tests;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::diag::{Diagnostics, Span};
use crate::ir::{
    ChartIr, GroupDef, InputDef, InputSpec, InstrumentDef, LegDef, NodeDef, Program, RiskIr,
    RuleIr, ScheduleIr, SeriesDef, Ty, UniverseDef, Value, VarDef,
};
use crate::parser::parse;
use crate::tree::{Form, Strategy, Timeframe};

pub use chart::{CHART, PALETTE, color_text, parse_color};
pub use requirements::{Requirements, SeriesNeed};

pub(crate) use form::in_indicator;
pub(crate) use lowered::{Binding, Clock, Lowered, Scope};
#[cfg(test)]
pub(crate) use warmup::own as warmup_of;

/// Bounds the checker enforces so a strategy stays cheap to run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Longest source text in bytes.
    pub source_bytes: usize,
    /// Most rules.
    pub rules: usize,
    /// Most instruments and selectors.
    pub instruments: usize,
    /// Most series.
    pub series: usize,
    /// Most members of one list universe.
    pub members: usize,
    /// Most bars of history one expression may read or warm up.
    pub history: usize,
    /// Most values in the stored tree.
    pub tree_nodes: usize,
    /// Most inputs.
    pub inputs: usize,
    /// Most vars.
    pub vars: usize,
    /// Most orders one evaluation may send.
    pub orders_per_evaluation: usize,
    /// Most plot, hline, fill, marker and background statements of an indicator.
    pub plots: usize,
    /// Most passes of one counted loop.
    pub loop_iterations: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            source_bytes: 64 * 1024,
            rules: 100,
            instruments: 30,
            series: 20,
            members: 200,
            history: 5_000,
            tree_nodes: 5_000,
            inputs: 50,
            vars: 100,
            orders_per_evaluation: 50,
            plots: 32,
            loop_iterations: 500,
        }
    }
}

/// Expression nodes one compile may build, so nested lets and functions cannot blow up.
const LOWERING_BUDGET: usize = 200_000;

/// Result of a check: the program when there is no error, and every finding.
#[derive(Clone, Debug)]
pub struct Compiled {
    /// The program; `None` when any error was found.
    pub program: Option<Program>,
    /// What the program needs from an engine.
    pub requirements: Option<Requirements>,
    /// Errors and warnings, sorted by position.
    pub diagnostics: Diagnostics,
}

/// Values for inputs, by input name, overriding the defaults.
pub type InputValues = serde_json::Map<String, serde_json::Value>;

/// What a check knows beyond the text.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    /// The chart an indicator is put on; a 1 minute chart when unknown, so a check before the
    /// indicator is on a chart accepts every timeframe a chart can have below it.
    pub chart_timeframe: Option<Timeframe>,
}

/// Parses and checks a text.
pub fn check_text(
    text: &str,
    inputs: &InputValues,
    limits: &Limits,
) -> (Option<Strategy>, Compiled) {
    check_text_in(text, inputs, limits, &Context::default())
}

/// Parses and checks a text in a context.
pub fn check_text_in(
    text: &str,
    inputs: &InputValues,
    limits: &Limits,
    context: &Context,
) -> (Option<Strategy>, Compiled) {
    check_text_by(text, limits, |tree| {
        compile_in(tree, inputs, limits, context)
    })
}

/// Parses a text and checks the tree with `check`.
pub(crate) fn check_text_by(
    text: &str,
    limits: &Limits,
    check: impl FnOnce(&Strategy) -> Compiled,
) -> (Option<Strategy>, Compiled) {
    if text.len() > limits.source_bytes {
        let mut diagnostics = Diagnostics::default();
        diagnostics.error(
            "too_long",
            format!("the text is longer than {} bytes", limits.source_bytes),
            Span::default(),
            "",
        );
        let compiled = Compiled {
            program: None,
            requirements: None,
            diagnostics,
        };
        return (None, compiled);
    }
    let parsed = parse(text);
    let Some(tree) = parsed.tree else {
        let compiled = Compiled {
            program: None,
            requirements: None,
            diagnostics: Diagnostics(parsed.diagnostics.sorted()),
        };
        return (None, compiled);
    };
    let mut compiled = check(&tree);
    // The parser already reports keywords used as names, at the name itself
    compiled.diagnostics.0.retain(|d| d.code != "reserved_word");
    let mut all = parsed.diagnostics;
    if all.has_errors() {
        compiled.program = None;
        compiled.requirements = None;
    }
    all.0.append(&mut compiled.diagnostics.0);
    compiled.diagnostics = Diagnostics(all.sorted());
    (Some(tree), compiled)
}

/// Checks a tree and compiles it with the given input values.
pub fn compile(tree: &Strategy, inputs: &InputValues, limits: &Limits) -> Compiled {
    compile_in(tree, inputs, limits, &Context::default())
}

/// Checks a tree and compiles it with the given input values, in a context.
pub fn compile_in(
    tree: &Strategy,
    inputs: &InputValues,
    limits: &Limits,
    context: &Context,
) -> Compiled {
    let mut compiler = Compiler::new(tree, limits, context);
    compiler.run(inputs);
    compiler.finish()
}

/// Compiles a tree with its used indicators copied in, reporting copied findings at the
/// `use indicator` line that brought them.
pub(crate) fn compile_expanded(
    expanded: &crate::uses::Expanded,
    inputs: &InputValues,
    limits: &Limits,
) -> Compiled {
    let mut compiler = Compiler::new(&expanded.tree, limits, &Context::default());
    compiler.instances = expanded.instances.clone();
    compiler.copied = expanded.origin.len();
    compiler.run(inputs);
    let mut compiled = compiler.finish();
    for d in &mut compiled.diagnostics.0 {
        d.path = own_path(&d.path, &expanded.origin);
    }
    compiled
}

// `items[N]...` of the expanded tree as a path of the tree the user wrote
fn own_path(path: &str, origin: &[usize]) -> String {
    let Some(rest) = path.strip_prefix("items[") else {
        return path.to_owned();
    };
    let Some((number, tail)) = rest.split_once(']') else {
        return path.to_owned();
    };
    let Ok(n) = number.parse::<usize>() else {
        return path.to_owned();
    };
    match origin.get(n) {
        Some(item) => format!("items[{item}]"),
        None => format!("items[{}]{tail}", n - origin.len()),
    }
}

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Symbol {
    Input(usize),
    Instrument(usize),
    Universe(usize),
    Series(usize),
    Let(usize),
    Define(usize),
    Var(usize),
    Leg(usize),
    Group(usize),
    /// A used indicator by the item index of its `use indicator` line.
    Indicator(usize),
}

impl Symbol {
    pub(crate) const fn kind(self) -> &'static str {
        match self {
            Self::Input(_) => "an input",
            Self::Instrument(_) => "an instrument",
            Self::Universe(_) => "a universe",
            Self::Series(_) => "a series",
            Self::Let(_) => "a let",
            Self::Define(_) => "a function",
            Self::Var(_) => "a var",
            Self::Leg(_) => "a leg",
            Self::Group(_) => "a group",
            Self::Indicator(_) => "a used indicator",
        }
    }
}

/// Compile state; one per check.
pub(crate) struct Compiler<'a> {
    pub(crate) tree: &'a Strategy,
    pub(crate) limits: &'a Limits,
    pub(crate) diags: Diagnostics,
    pub(crate) path: Vec<String>,
    pub(crate) symbols: HashMap<String, Symbol>,
    pub(crate) used: HashSet<String>,
    pub(crate) inputs: Vec<InputDef>,
    pub(crate) input_specs: Vec<InputSpec>,
    pub(crate) input_values: Vec<(Value, Ty)>,
    pub(crate) instruments: Vec<InstrumentDef>,
    pub(crate) universes: Vec<UniverseDef>,
    pub(crate) series: Vec<SeriesDef>,
    pub(crate) series_universe: Vec<Option<usize>>,
    pub(crate) nodes: Vec<NodeDef>,
    pub(crate) node_keys: HashMap<String, usize>,
    pub(crate) node_ready: Vec<(usize, usize)>,
    pub(crate) vars: Vec<VarDef>,
    pub(crate) legs: Vec<LegDef>,
    pub(crate) groups: Vec<GroupDef>,
    pub(crate) unnamed_legs: HashMap<(usize, usize), usize>,
    pub(crate) rule_item: usize,
    pub(crate) rule_orders: usize,
    pub(crate) let_stack: Vec<String>,
    pub(crate) define_stack: Vec<String>,
    pub(crate) budget: usize,
    pub(crate) loop_slots: usize,
    pub(crate) capital: Option<f64>,
    pub(crate) product: crate::tree::Product,
    pub(crate) uneven_warned: HashSet<String>,
    pub(crate) orders: usize,
    pub(crate) intraday_orders: usize,
    pub(crate) rules: Vec<RuleIr>,
    pub(crate) schedule: ScheduleIr,
    pub(crate) risk: RiskIr,
    pub(crate) form: Form,
    pub(crate) chart_timeframe: Timeframe,
    pub(crate) chart: Option<ChartIr>,
    /// Ranges of the counted loops being lowered, by slot.
    pub(crate) loop_ranges: Vec<(usize, i64, i64)>,
    /// Calls of used indicators and the copies they read.
    pub(crate) instances: crate::uses::Instances,
    /// Leading items copied from used indicators, which the user did not write.
    pub(crate) copied: usize,
}

impl<'a> Compiler<'a> {
    fn new(tree: &'a Strategy, limits: &'a Limits, context: &Context) -> Self {
        Self {
            tree,
            limits,
            diags: Diagnostics::default(),
            path: Vec::new(),
            symbols: HashMap::new(),
            used: HashSet::new(),
            inputs: Vec::new(),
            input_specs: Vec::new(),
            input_values: Vec::new(),
            instruments: Vec::new(),
            universes: Vec::new(),
            series: Vec::new(),
            series_universe: Vec::new(),
            nodes: Vec::new(),
            node_keys: HashMap::new(),
            node_ready: Vec::new(),
            vars: Vec::new(),
            legs: Vec::new(),
            groups: Vec::new(),
            unnamed_legs: HashMap::new(),
            rule_item: 0,
            rule_orders: 0,
            let_stack: Vec::new(),
            define_stack: Vec::new(),
            budget: LOWERING_BUDGET,
            loop_slots: 0,
            capital: None,
            product: crate::tree::Product::Intraday,
            uneven_warned: HashSet::new(),
            orders: 0,
            intraday_orders: 0,
            rules: Vec::new(),
            schedule: ScheduleIr::default(),
            risk: RiskIr::default(),
            form: tree.form,
            chart_timeframe: context
                .chart_timeframe
                .unwrap_or(Timeframe::Minutes { n: 1 }),
            chart: None,
            loop_ranges: Vec::new(),
            instances: crate::uses::Instances::new(),
            copied: 0,
        }
    }

    pub(crate) fn is_indicator(&self) -> bool {
        self.form == Form::Indicator
    }

    fn run(&mut self, inputs: &InputValues) {
        self.check_size();
        self.declare_names();
        self.declare_inputs(inputs);
        self.declare_markets();
        self.declare_settings();
        self.collect_legs();
        self.compile_blocks();
        self.compile_chart();
    }

    /// The tree path of the item being checked, such as `items[4].body[0].size`.
    pub(crate) fn here(&self) -> String {
        let mut out = String::new();
        for segment in &self.path {
            if !out.is_empty() && !segment.starts_with('[') {
                out.push('.');
            }
            out.push_str(segment);
        }
        out
    }

    pub(crate) fn push(&mut self, segment: impl Into<String>) {
        self.path.push(segment.into());
    }

    pub(crate) fn pop(&mut self) {
        self.path.pop();
    }

    pub(crate) fn error(&mut self, code: &str, message: impl Into<String>, span: Span) {
        let path = self.here();
        self.diags.error(code, message, span, &path);
    }

    pub(crate) fn warn(&mut self, code: &str, message: impl Into<String>, span: Span) {
        let path = self.here();
        self.diags.warning(code, message, span, &path);
    }

    fn check_size(&mut self) {
        let nodes = serde_json::to_value(self.tree)
            .map(|v| count_values(&v))
            .unwrap_or(0);
        if nodes > self.limits.tree_nodes {
            self.error(
                "too_large",
                format!(
                    "the strategy has {nodes} parts; at most {} are allowed",
                    self.limits.tree_nodes
                ),
                self.tree.span,
            );
        }
    }
}

fn count_values(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Array(items) => items.iter().map(count_values).sum(),
        serde_json::Value::Object(map) => 1 + map.values().map(count_values).sum::<usize>(),
        _ => 0,
    }
}

/// The closest of `candidates` to `name` when it is close enough to be a likely typo.
pub(crate) fn suggest<'n>(name: &str, candidates: impl Iterator<Item = &'n str>) -> Option<String> {
    let mut best: Option<(usize, &str)> = None;
    for candidate in candidates {
        let distance = edit_distance(name, candidate);
        let limit = name.len().max(candidate.len()).div_ceil(3);
        if distance <= limit && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, candidate));
        }
    }
    best.map(|(_, c)| c.to_owned())
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            let cost = usize::from(ca != *cb);
            row[j + 1] = (diagonal + cost).min(above + 1).min(row[j] + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}
