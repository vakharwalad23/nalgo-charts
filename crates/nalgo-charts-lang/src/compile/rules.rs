//! Rules and the events that start them.

use super::{Compiler, Scope, Symbol};
use crate::diag::Span;
use crate::ir::{EventIr, RuleIr, Ty};
use crate::tree::{Event, Item, Rule};

impl Compiler<'_> {
    pub(crate) fn compile_blocks(&mut self) {
        let tree = self.tree;
        for (index, item) in tree.items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Rule(rule) => {
                    #[cfg(feature = "strategy")]
                    {
                        self.strategy.rule_item = index;
                    }
                    self.rule(rule);
                }
                #[cfg(feature = "strategy")]
                Item::Schedule { entries, .. } => self.schedule(entries),
                #[cfg(feature = "strategy")]
                Item::Risk { entries, .. } => self.risk(entries),
                _ => {}
            }
            self.pop();
        }
    }

    fn rule(&mut self, rule: &Rule) {
        #[cfg(feature = "strategy")]
        let member = self.enter_rule(rule);
        #[cfg(feature = "strategy")]
        let scope = Scope::of_member(member);
        #[cfg(not(feature = "strategy"))]
        let scope = Scope::default();
        self.push("event");
        let event = self.event(&rule.event, rule.span);
        self.pop();
        let guard = rule.when.as_ref().map(|w| {
            self.push("when");
            let guard = self.typed(w, Ty::Bool, "`when`", &scope);
            self.pop();
            guard
        });
        let body = self.body(&rule.body, &scope);
        if let Some(event) = event {
            self.rules.push(RuleIr {
                event,
                guard,
                body,
                #[cfg(feature = "strategy")]
                member_universe: member,
                span: rule.span,
            });
        }
    }

    fn event(&mut self, event: &Event, span: Span) -> Option<EventIr> {
        match event {
            Event::Bar { series } => match self.resolve(series, &Scope::default()) {
                Some(Symbol::Series(s)) => Some(EventIr::Bar(s)),
                _ => {
                    self.error(
                        "unknown_series",
                        format!("`{series}` is not a series"),
                        span,
                    );
                    None
                }
            },
            #[cfg(feature = "strategy")]
            _ => self.strategy_event(event, span),
        }
    }
}
