//! Finds every leg and group before rules are compiled, so a rule may name a leg that a later
//! rule opens, and decides which legs are kept per member of a universe.

use super::{Compiler, Symbol};
use crate::diag::Span;
use crate::ir::{GroupDef, LegDef};
use crate::tree::{Event, ExprKind, Item, Order, Rule, Stmt};

impl Compiler<'_> {
    pub(crate) fn collect_legs(&mut self) {
        let tree = self.tree;
        let items = &tree.items;
        let mut pending: Vec<(usize, usize, &Rule)> = Vec::new();
        let mut number = 0;
        for (index, item) in items.iter().enumerate() {
            if let Item::Rule(rule) = item {
                number += 1;
                pending.push((index, number, rule));
            }
        }
        while !pending.is_empty() {
            let before = pending.len();
            let mut waiting = Vec::new();
            for (index, number, rule) in pending {
                match self.rule_member(rule) {
                    Some(member) => self.walk_rule(index, number, rule, member),
                    None => waiting.push((index, number, rule)),
                }
            }
            if waiting.len() == before {
                for (index, number, rule) in waiting {
                    self.walk_rule(index, number, rule, None);
                }
                break;
            }
            pending = waiting;
        }
    }

    /// The universe whose member a rule's event binds; `None` while the leg it names is unknown.
    pub(crate) fn rule_member(&self, rule: &Rule) -> Option<Option<usize>> {
        match &rule.event {
            Event::Bar { series } => match self.symbols.get(series) {
                Some(Symbol::Series(s)) => {
                    Some(self.strategy.series_universe.get(*s).copied().flatten())
                }
                _ => Some(None),
            },
            Event::Fill { leg }
            | Event::Exit { leg, .. }
            | Event::Reject { leg }
            | Event::Cancel { leg } => {
                if leg == "any" {
                    return Some(None);
                }
                match self.symbols.get(leg) {
                    Some(Symbol::Leg(l)) => Some(self.strategy.legs.get(*l).and_then(|d| d.per)),
                    Some(Symbol::Group(g)) => {
                        Some(self.strategy.groups.get(*g).and_then(|d| d.per))
                    }
                    Some(_) => Some(None),
                    None => None,
                }
            }
            _ => Some(None),
        }
    }

    fn walk_rule(&mut self, index: usize, number: usize, rule: &Rule, member: Option<usize>) {
        self.push(format!("items[{index}]"));
        let mut ordinal = 0;
        let bound: Vec<usize> = member.into_iter().collect();
        self.walk(index, number, &rule.body, &bound, &mut ordinal);
        self.pop();
    }

    fn walk(
        &mut self,
        item: usize,
        number: usize,
        body: &[Stmt],
        bound: &[usize],
        ordinal: &mut usize,
    ) {
        for stmt in body {
            match stmt {
                Stmt::Order(order) => {
                    *ordinal += 1;
                    self.register_order(item, number, *ordinal, order, bound.last().copied());
                }
                Stmt::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for branch in branches {
                        self.walk(item, number, &branch.body, bound, ordinal);
                    }
                    if let Some(otherwise) = otherwise {
                        self.walk(item, number, otherwise, bound, ordinal);
                    }
                }
                Stmt::For { set, body, .. } => {
                    let mut inner = bound.to_vec();
                    if let Some(u) = self.set_universe(&set.kind) {
                        inner.push(u);
                    }
                    self.walk(item, number, body, &inner, ordinal);
                }
                _ => {}
            }
        }
    }

    /// The universe a `for` set iterates, read from its shape.
    pub(crate) fn set_universe(&self, set: &ExprKind) -> Option<usize> {
        let name = match set {
            ExprKind::Name { name } => Some(name),
            ExprKind::Call { name, args, named } => {
                let (position, key) = match name.as_str() {
                    "top" | "bottom" => (1, "universe"),
                    "held" => (0, "universe"),
                    _ => return None,
                };
                let arg = args
                    .get(position)
                    .or_else(|| named.iter().find(|a| a.name == key).map(|a| &a.value));
                match arg.map(|a| &a.kind) {
                    Some(ExprKind::Name { name }) => Some(name),
                    _ => None,
                }
            }
            _ => None,
        }?;
        match self.symbols.get(name) {
            Some(Symbol::Universe(u)) => Some(*u),
            _ => None,
        }
    }

    fn register_order(
        &mut self,
        item: usize,
        number: usize,
        ordinal: usize,
        order: &Order,
        per: Option<usize>,
    ) {
        let leg = match &order.leg {
            Some(name) => self.register_leg(name, per, order.span),
            None => {
                let name = format!("rule{number}.order{ordinal}");
                self.strategy.legs.push(LegDef {
                    name,
                    per,
                    span: order.span,
                });
                Some(self.strategy.legs.len() - 1)
            }
        };
        if let Some(leg) = leg
            && order.leg.is_none()
        {
            self.strategy.unnamed_legs.insert((item, ordinal), leg);
        }
        if let Some(group) = &order.group {
            self.register_group(group, per, order.span);
        }
    }

    fn register_leg(&mut self, name: &str, per: Option<usize>, span: Span) -> Option<usize> {
        match self.symbols.get(name) {
            Some(Symbol::Leg(l)) => {
                let l = *l;
                if self.strategy.legs.get(l).is_some_and(|d| d.per != per) {
                    self.error(
                        "leg_scope_conflict",
                        format!("`{name}` is opened both inside and outside a loop over a universe (or over two universes); one leg name serves one kind of place"),
                        span,
                    );
                }
                Some(l)
            }
            Some(_) => {
                self.declare(name, Symbol::Leg(usize::MAX), span);
                None
            }
            None => {
                self.strategy.legs.push(LegDef {
                    name: name.to_owned(),
                    per,
                    span,
                });
                self.declare(name, Symbol::Leg(self.strategy.legs.len() - 1), span);
                Some(self.strategy.legs.len() - 1)
            }
        }
    }

    fn register_group(&mut self, name: &str, per: Option<usize>, span: Span) {
        match self.symbols.get(name) {
            Some(Symbol::Group(g)) => {
                if self.strategy.groups.get(*g).is_some_and(|d| d.per != per) {
                    self.error("group_scope_conflict", format!("the legs of group `{name}` must all be kept per member of the same universe, or none"), span);
                }
            }
            Some(_) => self.declare(name, Symbol::Group(usize::MAX), span),
            None => {
                self.strategy.groups.push(GroupDef {
                    name: name.to_owned(),
                    per,
                });
                self.declare(name, Symbol::Group(self.strategy.groups.len() - 1), span);
            }
        }
    }
}
