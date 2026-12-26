//! Writes the sections as indicator text, checks it, turns every unit the checker rejects into a
//! comment, and prints the result in the canonical layout.

use std::fmt::Write as _;

use super::model::{Body, Model, Unit, note};
use super::scope::Mapper;
use super::{Dropped, Translation};
use nalgo_charts_lang::compile::{Context, InputValues, Limits, check_text_in};
use nalgo_charts_lang::printer::quote;

/// Rounds of checking; each one turns every rejected unit into a comment.
const ROUNDS: usize = 40;
/// Time the rounds may take; what still fails is left as findings so no script holds a thread.
const BUDGET: std::time::Duration = std::time::Duration::from_secs(2);

/// Where a unit is: its section, then indices into nested bodies (index, part, index, ...).
type Path = (usize, Vec<usize>);

impl Mapper {
    /// Adds the vars that keep earlier values, the bar count and the first-bar flag.
    pub(super) fn finish(&mut self) {
        let mut shifts = Vec::new();
        if self.vars.iter().any(|v| v.started && !v.chain.is_empty()) {
            self.first_bar();
        }
        for v in &self.vars {
            let Some((ty, start)) = v.ty.var_type() else {
                continue;
            };
            for (k, name) in v.chain.iter().enumerate().rev() {
                self.model.vars.push(Unit::line(
                    Default::default(),
                    name,
                    format!("var {name}: {ty} = {start}"),
                ));
                let from = match (k.checked_sub(1), &self.first_bar) {
                    (Some(earlier), _) => v.chain.get(earlier).cloned().unwrap_or_default(),
                    (None, Some(first)) if v.started => {
                        format!("if {first} then {start} else {}", v.name)
                    }
                    (None, _) => v.name.clone(),
                };
                shifts.push(Unit::line(
                    Default::default(),
                    name,
                    format!("set {name} = {from}"),
                ));
            }
        }
        if let Some(name) = self.bar_index.clone() {
            self.model.vars.push(Unit::line(
                Default::default(),
                "bar_index",
                format!("var {name} = -1"),
            ));
            self.model.prologue.push(Unit::line(
                Default::default(),
                "bar_index",
                format!("set {name} = {name} + 1"),
            ));
        }
        self.model.prologue.extend(shifts);
        if let Some(name) = self.first_bar.clone() {
            self.model.vars.push(Unit::line(
                Default::default(),
                "var",
                format!("var {name} = true"),
            ));
            self.model.epilogue.push(Unit::line(
                Default::default(),
                "var",
                format!("set {name} = false"),
            ));
        }
    }
}

/// Checks and formats the indicator text.
pub(super) fn finish(mut model: Model, pine: &str) -> Translation {
    let source: Vec<&str> = pine.lines().collect();
    let started = std::time::Instant::now();
    for _ in 0..ROUNDS {
        if started.elapsed() > BUDGET {
            break;
        }
        let (text, owners) = write(&model);
        let (_, compiled) = check_text_in(
            &text,
            &InputValues::new(),
            &Limits::default(),
            &Context::default(),
        );
        let mut rejected: Vec<(Path, String)> = Vec::new();
        for d in compiled.diagnostics.0.iter().filter(|d| d.is_error()) {
            let Some(span) = d.span else {
                continue;
            };
            let line = usize::try_from(span.line).unwrap_or(0);
            let Some(Some(path)) = owners.get(line.wrapping_sub(1)) else {
                continue;
            };
            if !rejected.iter().any(|(p, _)| p == path) {
                rejected.push((
                    path.clone(),
                    format!("the translation does not check ({}): {}", d.code, d.message),
                ));
            }
        }
        let mut changed = false;
        for (path, message) in rejected {
            changed |= reject(&mut model, &path, &message, &source);
        }
        if !changed {
            // A read that became something else, such as a level of the session before, leaves its
            // series behind
            let unused = |line: usize| {
                compiled.diagnostics.0.iter().any(|d| {
                    d.code == "unused_name" && d.span.is_some_and(|s| s.line as usize == line + 1)
                })
            };
            let series: Vec<usize> = owners
                .iter()
                .enumerate()
                .filter_map(|(line, owner)| match owner {
                    Some((1, path)) if unused(line) => path.first().copied(),
                    _ => None,
                })
                .collect();
            for i in series.into_iter().rev() {
                model.series.remove(i);
            }
            break;
        }
    }
    let (text, _) = write(&model);
    let text = match nalgo_charts_lang::parser::parse(&text).tree {
        Some(tree) => nalgo_charts_lang::printer::print(&tree),
        None => format!(
            "indicator {}\npane\n\n# the translation could not be written; see the dropped list\n",
            quote(&model.title)
        ),
    };
    let mut dropped: Vec<Dropped> = model.dropped;
    dropped.sort_by_key(|d| (d.line, d.column));
    Translation { text, dropped }
}

fn section(model: &mut Model, index: usize) -> Option<&mut Vec<Unit>> {
    Some(match index {
        0 => &mut model.inputs,
        1 => &mut model.series,
        2 => &mut model.lets,
        3 => &mut model.vars,
        4 => &mut model.prologue,
        5 => &mut model.rule,
        6 => &mut model.epilogue,
        7 => &mut model.plots,
        _ => return None,
    })
}

fn unit_at<'a>(model: &'a mut Model, path: &Path) -> Option<&'a mut Unit> {
    let (first, rest) = path.1.split_first()?;
    let mut unit = section(model, path.0)?.get_mut(*first)?;
    let mut rest = rest;
    while let [part, index, tail @ ..] = rest {
        let Body::Block { body, parts, .. } = &mut unit.body else {
            return None;
        };
        let list = if *part == 0 {
            body
        } else {
            &mut parts.get_mut(part - 1)?.1
        };
        unit = list.get_mut(*index)?;
        rest = tail;
    }
    Some(unit)
}

// Turns a rejected unit into a comment; false when it already is one
fn reject(model: &mut Model, path: &Path, message: &str, source: &[&str]) -> bool {
    let Some(unit) = unit_at(model, path) else {
        return false;
    };
    if matches!(unit.body, Body::Comment(_)) {
        return false;
    }
    let pos = unit.pos;
    let what = if unit.what.is_empty() {
        "statement".to_owned()
    } else {
        unit.what.clone()
    };
    let line = usize::try_from(pos.line).unwrap_or(0);
    let shown = source.get(line.wrapping_sub(1)).map_or("", |l| l.trim());
    unit.body = Body::Comment(note(pos, &what, shown));
    model.dropped.push(Dropped {
        line: pos.line,
        column: pos.col,
        what,
        message: message.to_owned(),
    });
    true
}

struct Writer {
    text: String,
    owners: Vec<Option<Path>>,
}

impl Writer {
    fn line(&mut self, indent: usize, text: &str, owner: Option<Path>) {
        for _ in 0..indent {
            self.text.push_str("  ");
        }
        let _ = writeln!(self.text, "{text}");
        self.owners.push(owner);
    }

    fn units(&mut self, units: &[Unit], indent: usize, section: usize, prefix: &[usize]) {
        for (i, u) in units.iter().enumerate() {
            let mut path = prefix.to_vec();
            path.push(i);
            self.unit(u, indent, section, &path);
        }
    }

    fn unit(&mut self, u: &Unit, indent: usize, section: usize, path: &[usize]) {
        let owner = Some((section, path.to_vec()));
        match &u.body {
            Body::Line(t) => self.line(indent, t, owner),
            Body::Comment(t) => {
                let one: String = t
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                self.line(indent, &format!("# {one}"), owner);
            }
            Body::Block { head, body, parts } => {
                self.line(indent, head, owner.clone());
                let mut inner = path.to_vec();
                inner.push(0);
                self.units(body, indent + 1, section, &inner);
                for (k, (opening, units)) in parts.iter().enumerate() {
                    self.line(indent, opening, owner.clone());
                    let mut inner = path.to_vec();
                    inner.push(k + 1);
                    self.units(units, indent + 1, section, &inner);
                }
                self.line(indent, "end", owner);
            }
        }
    }
}

// The text and, per line, the unit that wrote it
fn write(model: &Model) -> (String, Vec<Option<Path>>) {
    let mut w = Writer {
        text: String::new(),
        owners: Vec::new(),
    };
    w.line(0, &format!("indicator {}", quote(&model.title)), None);
    w.line(0, if model.overlay { "overlay" } else { "pane" }, None);
    for (index, units) in [&model.inputs, &model.series, &model.lets, &model.vars]
        .into_iter()
        .enumerate()
    {
        w.units(units, 0, index, &[]);
    }
    if !(model.prologue.is_empty() && model.rule.is_empty() && model.epilogue.is_empty()) {
        w.line(0, "on bar chart", None);
        w.units(&model.prologue, 1, 4, &[]);
        w.units(&model.rule, 1, 5, &[]);
        w.units(&model.epilogue, 1, 6, &[]);
        w.line(0, "end", None);
    }
    w.units(&model.plots, 0, 7, &[]);
    (w.text, w.owners)
}
