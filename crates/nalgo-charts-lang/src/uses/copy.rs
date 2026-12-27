//! One copy of a used indicator for one call: its items renamed into the strategy, without
//! the ones the read titles do not need.

use std::collections::{HashMap, HashSet};

use super::rename::Renamer;
use super::walk::mentioned;
use super::{Instance, Loaded, Refused, first_error};
use crate::compile::Limits;
use crate::tree::{Expr, ExprKind, Item, NamedArg, Strategy, Timeframe};

/// The strategy series a call reads.
struct SeriesRead {
    series: String,
    source: String,
    timeframe: Timeframe,
    universe: Option<String>,
}

/// One copy of an indicator for one call.
pub(super) struct Copier<'a> {
    pub strategy: &'a Strategy,
    pub source: &'a Loaded,
    pub alias: &'a str,
    pub number: usize,
    pub limits: &'a Limits,
}

impl Copier<'_> {
    /// The series a call reads, its source and timeframe, and the universe when the source is
    /// one (the copy then keeps one value of each var per member).
    fn series_of(&self, args: &[Expr]) -> Result<SeriesRead, Refused> {
        let alias = self.alias;
        let refuse = || {
            (
                "needs_series",
                format!("`{alias}` reads one series of the strategy, such as {alias}(bars)"),
            )
        };
        let [arg] = args else {
            return Err(refuse());
        };
        let ExprKind::Name { name } = &arg.kind else {
            return Err(refuse());
        };
        let universes: HashSet<&str> = self
            .strategy
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Universe { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        self.strategy
            .items
            .iter()
            .find_map(|i| match i {
                Item::Series {
                    name: n,
                    source,
                    timeframe,
                    ..
                } if n == name => Some(SeriesRead {
                    series: n.clone(),
                    source: source.clone(),
                    timeframe: *timeframe,
                    universe: universes.contains(source.as_str()).then(|| source.clone()),
                }),
                _ => None,
            })
            .ok_or_else(refuse)
    }

    fn check_inputs(&self, named: &[NamedArg]) -> Result<(), Refused> {
        let inputs: Vec<&crate::tree::Input> = self
            .source
            .tree
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Input(input) => Some(input),
                _ => None,
            })
            .collect();
        for arg in named {
            let Some(input) = inputs.iter().find(|i| i.name == arg.name) else {
                let names: Vec<&str> = inputs.iter().map(|i| i.name.as_str()).collect();
                let listed = if names.is_empty() {
                    "it has none".to_owned()
                } else {
                    format!("its inputs are {}", names.join(", "))
                };
                return Err((
                    "unknown_argument",
                    format!(
                        "`{}` is not an input of `{}`; {listed}",
                        arg.name, self.alias
                    ),
                ));
            };
            let number = |e: &Option<Expr>| match e.as_ref().map(|e| &e.kind) {
                Some(ExprKind::Number { value }) => Some(*value),
                _ => None,
            };
            if let ExprKind::Number { value } = arg.value.kind {
                let low = number(&input.min).is_some_and(|m| value < m);
                let high = number(&input.max).is_some_and(|m| value > m);
                if low || high {
                    return Err((
                        "out_of_range",
                        format!(
                            "{value} is outside the bounds of the input `{}`",
                            input.name
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    fn prefix(&self, taken: &HashSet<String>) -> String {
        let mut number = self.number;
        loop {
            let p = if number == 1 {
                format!("{}__", self.alias)
            } else {
                format!("{}{number}__", self.alias)
            };
            if !taken.iter().any(|t| t.starts_with(&p)) {
                return p;
            }
            number += 1;
        }
    }

    pub fn build(
        &self,
        args: &[Expr],
        named: &[NamedArg],
        titles: &HashSet<String>,
        taken: &mut HashSet<String>,
    ) -> Result<(Instance, Vec<Item>), Refused> {
        let SeriesRead {
            series,
            source: instrument,
            timeframe,
            universe,
        } = self.series_of(args)?;
        self.check_inputs(named)?;
        if let Some(error) = first_error(&self.source.text, self.limits, Some(timeframe)) {
            return Err((
                "indicator_has_errors",
                format!(
                    "`{}` on a {} series: {error}",
                    self.alias,
                    crate::printer::timeframe_text(timeframe)
                ),
            ));
        }
        let prefix = self.prefix(taken);
        let items = &self.source.tree.items;
        let mut names = HashMap::new();
        for item in items {
            if let Some(n) = declared(item) {
                names.insert(n.to_owned(), format!("{prefix}{n}"));
            }
        }
        let renamer = Renamer {
            names: &names,
            chart: &series,
            span: self.source.span,
        };
        let keep = reachable(items, titles);
        let none = HashSet::new();
        let mut out = Vec::new();
        for item in items {
            let kept = declared(item).is_some_and(|n| keep.contains(n));
            match item {
                Item::Input(input) if kept => {
                    let mut value = named
                        .iter()
                        .find(|a| a.name == input.name)
                        .map_or_else(|| input.default.clone(), |a| a.value.clone());
                    // An override is the strategy's own expression, so it keeps its names
                    if !named.iter().any(|a| a.name == input.name) {
                        renamer.expr(&mut value, &none);
                    }
                    value.span = self.source.span;
                    out.push(Item::Let {
                        name: renamer.top(&input.name),
                        value,
                        span: self.source.span,
                    });
                }
                Item::Series {
                    name, timeframe, ..
                } if kept => out.push(Item::Series {
                    name: renamer.top(name),
                    source: instrument.clone(),
                    timeframe: *timeframe,
                    span: self.source.span,
                }),
                Item::Let { name, value, .. } if kept => {
                    let mut value = value.clone();
                    renamer.expr(&mut value, &none);
                    out.push(Item::Let {
                        name: renamer.top(name),
                        value,
                        span: self.source.span,
                    });
                }
                Item::Define {
                    name, params, body, ..
                } if kept => {
                    let mut body = body.clone();
                    let locals: HashSet<String> = params.iter().cloned().collect();
                    renamer.expr(&mut body, &locals);
                    out.push(Item::Define {
                        name: renamer.top(name),
                        params: params.clone(),
                        body,
                        span: self.source.span,
                    });
                }
                Item::Var(v) if kept => {
                    let mut v = v.clone();
                    v.name = renamer.top(&v.name);
                    v.per.clone_from(&universe);
                    renamer.expr(&mut v.initial, &none);
                    v.span = self.source.span;
                    out.push(Item::Var(v));
                }
                Item::Rule(rule) if rule_kept(rule, &keep) => {
                    let mut rule = rule.clone();
                    renamer.rule(&mut rule);
                    out.push(Item::Rule(rule));
                }
                _ => {}
            }
        }
        let mut instance = Instance::default();
        let plot = |title: &str, value: &Expr, kind: &str, index: usize, out: &mut Vec<Item>| {
            let name = format!("{prefix}{kind}{index}");
            let mut value = value.clone();
            renamer.expr(&mut value, &none);
            out.push(Item::Let {
                name: name.clone(),
                value,
                span: self.source.span,
            });
            (title.to_owned(), name)
        };
        let (mut p, mut h, mut m) = (0, 0, 0);
        for item in items {
            match item {
                Item::Plot(x) if titles.contains(&x.title) => {
                    instance
                        .plots
                        .push(plot(&x.title, &x.value, "plot", p, &mut out));
                }
                Item::Hline(x) if titles.contains(&x.title) => {
                    instance
                        .plots
                        .push(plot(&x.title, &x.value, "line", h, &mut out));
                }
                Item::Marker(x) if titles.contains(&x.text) => {
                    instance
                        .markers
                        .push(plot(&x.text, &x.condition, "marker", m, &mut out));
                }
                Item::Plot(x) => instance.plots.push((x.title.clone(), String::new())),
                Item::Hline(x) => instance.plots.push((x.title.clone(), String::new())),
                Item::Marker(x) => instance.markers.push((x.text.clone(), String::new())),
                _ => {}
            }
            match item {
                Item::Plot(_) => p += 1,
                Item::Hline(_) => h += 1,
                Item::Marker(_) => m += 1,
                _ => {}
            }
        }
        for item in &out {
            if let Some(n) = declared(item) {
                taken.insert(n.to_owned());
            }
        }
        Ok((instance, out))
    }
}

/// The top-level name an indicator item declares.
fn declared(item: &Item) -> Option<&str> {
    match item {
        Item::Input(i) => Some(&i.name),
        Item::Series { name, .. } | Item::Let { name, .. } | Item::Define { name, .. } => {
            Some(name)
        }
        Item::Var(v) => Some(&v.name),
        _ => None,
    }
}

fn rule_kept(rule: &crate::tree::Rule, keep: &HashSet<String>) -> bool {
    let mut sets = HashSet::new();
    if let Ok(json) = serde_json::to_value(&rule.body) {
        sets_in(&json, &mut sets);
    }
    sets.iter().any(|v| keep.contains(v))
}

fn sets_in(v: &serde_json::Value, out: &mut HashSet<String>) {
    match v {
        serde_json::Value::Object(map) => {
            if map.get("kind").and_then(|k| k.as_str()) == Some("set")
                && let Some(var) = map.get("var").and_then(|v| v.as_str())
            {
                out.insert(var.to_owned());
            }
            for value in map.values() {
                sets_in(value, out);
            }
        }
        serde_json::Value::Array(list) => {
            for value in list {
                sets_in(value, out);
            }
        }
        _ => {}
    }
}

/// Top-level names the read titles need, and the rules that set the vars among them.
fn reachable(items: &[Item], titles: &HashSet<String>) -> HashSet<String> {
    let mut keep = HashSet::new();
    for item in items {
        match item {
            Item::Plot(p) if titles.contains(&p.title) => keep.extend(mentioned(&p.value)),
            Item::Hline(h) if titles.contains(&h.title) => keep.extend(mentioned(&h.value)),
            Item::Marker(m) if titles.contains(&m.text) => keep.extend(mentioned(&m.condition)),
            _ => {}
        }
    }
    loop {
        let before = keep.len();
        for item in items {
            match item {
                Item::Rule(rule) if rule_kept(rule, &keep) => keep.extend(mentioned(rule)),
                Item::Rule(_) => {}
                other => {
                    if declared(other).is_some_and(|n| keep.contains(n)) {
                        keep.extend(mentioned(other));
                    }
                }
            }
        }
        if keep.len() == before {
            return keep;
        }
    }
}
