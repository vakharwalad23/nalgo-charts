//! Strategies reading saved indicators. Each distinct call of a used indicator, such as
//! `rb(bars, length: 21)`, becomes a copy of the indicator's items under prefixed names, placed
//! before the strategy's own items so its rules run first on every bar.

mod copy;
mod rename;
mod walk;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::compile::{Context, InputValues, Limits};
use crate::diag::{Diagnostics, Span};
use crate::parser::parse;
use crate::tree::{Expr, ExprKind, Form, Item, Strategy, Timeframe};
use copy::Copier;
use walk::{Call, find_calls, mentioned};

/// A saved indicator version a strategy uses, with the text the check reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedIndicator {
    /// The indicator's name as the `use indicator` line writes it.
    pub name: String,
    /// The pinned version.
    pub version: u32,
    /// The version's text.
    pub text: String,
}

/// The indicators a strategy uses, by name and version, in the order written.
pub fn used_indicators(tree: &Strategy) -> Vec<(String, u32)> {
    tree.items
        .iter()
        .filter_map(|item| match item {
            Item::UseIndicator { name, version, .. } => Some((name.clone(), *version)),
            _ => None,
        })
        .collect()
}

/// What one call of a used indicator reads: plot and line titles and marker texts, by the
/// names of the lets that hold them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Instance {
    pub plots: Vec<(String, String)>,
    pub markers: Vec<(String, String)>,
}

/// Why a call cannot be read; the code is empty when the `use indicator` line already reported
/// it.
pub(crate) type Refused = (&'static str, String);

/// Every call of a used indicator by `call_key`.
pub(crate) type Instances = HashMap<String, Result<Instance, Refused>>;

/// The key two calls share when they read the same copy: the call as stored.
pub(crate) fn call_key(target: &Expr) -> Option<String> {
    serde_json::to_value(target).ok().map(|v| v.to_string())
}

/// A strategy with its used indicators copied in.
pub(crate) struct Expanded {
    pub tree: Strategy,
    pub instances: Instances,
    /// The item of the original tree each copied item came from, by copied item.
    pub origin: Vec<usize>,
    pub diagnostics: Diagnostics,
}

struct Loaded {
    tree: Strategy,
    text: String,
    item: usize,
    span: Span,
}

/// The canonical name a check looks an indicator up by.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn first_error(text: &str, limits: &Limits, timeframe: Option<Timeframe>) -> Option<String> {
    let context = Context {
        chart_timeframe: timeframe,
    };
    let (_, compiled) = crate::compile::check_text_in(text, &InputValues::new(), limits, &context);
    compiled
        .diagnostics
        .0
        .iter()
        .find(|d| d.is_error())
        .map(|d| d.message.clone())
}

fn load(
    tree: &Strategy,
    used: &[UsedIndicator],
    limits: &Limits,
    diagnostics: &mut Diagnostics,
) -> HashMap<String, Loaded> {
    let mut loaded = HashMap::new();
    for (index, item) in tree.items.iter().enumerate() {
        let Item::UseIndicator {
            name,
            version,
            alias,
            span,
        } = item
        else {
            continue;
        };
        let path = format!("items[{index}]");
        let Some(found) = used
            .iter()
            .find(|u| same_name(&u.name, name) && u.version == *version)
        else {
            diagnostics.error(
                "unknown_indicator",
                format!("no saved indicator \"{name}\" with version {version}"),
                *span,
                &path,
            );
            continue;
        };
        let parsed = parse(&found.text)
            .tree
            .filter(|t| t.form == Form::Indicator);
        let error = first_error(&found.text, limits, None);
        match (parsed, error) {
            (Some(t), None) => {
                loaded.insert(
                    alias.clone(),
                    Loaded {
                        tree: t,
                        text: found.text.clone(),
                        item: index,
                        span: *span,
                    },
                );
            }
            (_, error) => diagnostics.error(
                "indicator_has_errors",
                format!(
                    "\"{name}\" version {version} does not check as an indicator: {}",
                    error.unwrap_or_else(|| "it is not an indicator".to_owned())
                ),
                *span,
                &path,
            ),
        }
    }
    loaded
}

/// Expands every call of a used indicator into the tree.
pub(crate) fn expand(tree: &Strategy, used: &[UsedIndicator], limits: &Limits) -> Expanded {
    let mut diagnostics = Diagnostics::default();
    let loaded = load(tree, used, limits, &mut diagnostics);
    let aliases: HashSet<String> = tree
        .items
        .iter()
        .filter_map(|i| match i {
            Item::UseIndicator { alias, .. } => Some(alias.clone()),
            _ => None,
        })
        .collect();
    let mut instances = Instances::new();
    let mut copied: Vec<Item> = Vec::new();
    let mut origin = Vec::new();
    if aliases.is_empty() {
        return Expanded {
            tree: tree.clone(),
            instances,
            origin,
            diagnostics,
        };
    }
    let mut taken = mentioned(tree);
    let mut calls: Vec<(String, Call)> = find_calls(tree, &aliases).into_iter().collect();
    calls.sort_by(|a, b| a.0.cmp(&b.0));
    let mut copies: HashMap<String, usize> = HashMap::new();
    for (key, call) in calls {
        let ExprKind::Call { name, args, named } = &call.target.kind else {
            continue;
        };
        let Some(source) = loaded.get(name) else {
            instances.insert(key, Err(("", String::new())));
            continue;
        };
        let n = copies.entry(name.clone()).or_insert(0);
        *n += 1;
        let result = Copier {
            strategy: tree,
            source,
            alias: name,
            number: *n,
            limits,
        }
        .build(args, named, &call.titles, &mut taken);
        match result {
            Ok((instance, items)) => {
                origin.extend(std::iter::repeat_n(source.item, items.len()));
                copied.extend(items);
                instances.insert(key, Ok(instance));
            }
            Err(refused) => {
                instances.insert(key, Err(refused));
            }
        }
    }
    let mut expanded = tree.clone();
    let own = std::mem::take(&mut expanded.items);
    expanded.items = copied;
    expanded.items.extend(own);
    Expanded {
        tree: expanded,
        instances,
        origin,
        diagnostics,
    }
}

/// Compiles a tree with the texts of the indicators it uses.
pub fn compile_with(
    tree: &Strategy,
    inputs: &InputValues,
    limits: &Limits,
    used: &[UsedIndicator],
) -> crate::Compiled {
    let expanded = expand(tree, used, limits);
    let mut compiled = crate::compile::compile_expanded(&expanded, inputs, limits);
    compiled
        .diagnostics
        .0
        .append(&mut expanded.diagnostics.0.clone());
    compiled.diagnostics = Diagnostics(compiled.diagnostics.sorted());
    if compiled.diagnostics.errors() > 0 {
        compiled.program = None;
        compiled.requirements = None;
    }
    compiled
}

/// Parses and checks a strategy text with the texts of the indicators it uses.
pub fn check_text_with(
    text: &str,
    inputs: &InputValues,
    limits: &Limits,
    used: &[UsedIndicator],
) -> (Option<Strategy>, crate::Compiled) {
    crate::compile::check_text_by(text, limits, |tree| {
        compile_with(tree, inputs, limits, used)
    })
}
