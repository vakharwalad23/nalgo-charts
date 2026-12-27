//! Orders: size, price, leg, group, options and exit specs.

use super::{Compiler, Scope, Symbol};
use crate::ir::{GroupRef, LegRef, OrderIr, SpecIr, St, TrailIr, Ty, Value};
use crate::tree::{ExitKind, ExitSpec, Order, Price, Product, SizeKind, Trail, Validity};

impl Compiler<'_> {
    pub(crate) fn order(&mut self, order: &Order, scope: &Scope) -> Option<St> {
        self.strategy.orders += 1;
        self.strategy.rule_orders += 1;
        let ordinal = self.strategy.rule_orders;
        self.push("instrument");
        let instrument = self.typed(&order.instrument, Ty::Instrument, "the instrument", scope);
        self.pop();
        self.push("size");
        let size = self.size(order, scope);
        self.pop();
        self.push("price");
        let (limit, trigger) = match &order.price {
            Price::Market => (None, None),
            Price::Limit { price } => (Some(self.price(price, "the limit price", scope)), None),
            Price::Stop { trigger, limit } => (
                limit
                    .as_ref()
                    .map(|p| self.price(p, "the limit price", scope)),
                Some(self.price(trigger, "the trigger price", scope)),
            ),
        };
        self.pop();
        let leg = self.order_leg(order, ordinal, scope)?;
        let group = order
            .group
            .as_ref()
            .and_then(|name| match self.resolve(name, scope) {
                Some(Symbol::Group(g)) => {
                    let per = self.strategy.groups.get(g).and_then(|d| d.per);
                    Some(GroupRef {
                        group: g,
                        member: Self::current_member(per, scope),
                    })
                }
                _ => None,
            });
        if order.all_or_none && order.group.is_none() {
            self.error(
                "all_or_none_needs_group",
                "all_or_none applies to a group: write group name all_or_none",
                order.span,
            );
        }
        let product = order.product.unwrap_or(self.strategy.product);
        if product == Product::Intraday {
            self.strategy.intraday_orders += 1;
        }
        let after = order.after.as_ref().and_then(|name| {
            self.push("after");
            let after = self.named_leg(name, order.span, scope);
            self.pop();
            after
        });
        if after.as_ref().is_some_and(|a| a.leg == leg.leg) {
            self.error(
                "after_same_leg",
                "an order cannot wait for its own leg to fill",
                order.span,
            );
        }
        let cancel_after = order.cancel_after.map(|d| d.seconds());
        if cancel_after == Some(0) {
            self.error(
                "invalid_duration",
                "cancel_after needs a duration above zero",
                order.span,
            );
        }
        if cancel_after.is_some() && matches!(order.price, Price::Market) {
            self.warn(
                "cancel_after_market",
                "a market order fills at once, so cancel_after has nothing to cancel",
                order.span,
            );
        }
        self.push("stop_loss");
        let stop_loss = order.stop_loss.as_ref().map(|s| self.spec(s, false, scope));
        self.pop();
        let mut targets = Vec::with_capacity(order.targets.len());
        let mut parts = 0.0;
        for (i, target) in order.targets.iter().enumerate() {
            self.push(format!("targets[{i}]"));
            let spec = self.spec(&target.spec, false, scope);
            let qty = target.exit.as_ref().map(|e| {
                let l = self.lower(e, scope);
                if self.expect(&l, Ty::Percent, "the part a target closes", e.span) {
                    match l.value() {
                        Some(Value::Num(p)) if *p <= 0.0 || *p > 1.0 => {
                            self.error(
                                "out_of_range",
                                "the part a target closes is above 0% and at most 100%",
                                e.span,
                            );
                        }
                        Some(Value::Num(p)) => parts += p,
                        _ => {}
                    }
                }
                l.ex
            });
            if qty.is_none() {
                if i + 1 < order.targets.len() {
                    self.error(
                        "target_rest_not_last",
                        "a target without qty closes the rest of the leg, so only the last target can leave out qty",
                        target.spec.value.span,
                    );
                } else if order.targets.len() > 1 {
                    parts += 1e-6;
                }
            }
            targets.push((spec, qty));
            self.pop();
        }
        if parts > 1.0 + 1e-9 {
            self.error("targets_over_100", "the targets close more than the whole leg; give each a qty that adds up to 100% at most", order.span);
        }
        self.push("trail");
        let trail = order.trail.as_ref().map(|t| self.trail(t, false, scope));
        self.pop();
        let exit_at = order
            .exit_at
            .as_ref()
            .map(|e| self.typed(e, Ty::Time, "exit_at", scope));
        let on_close = order
            .on_close
            .as_ref()
            .and_then(|name| match self.resolve(name, scope) {
                Some(Symbol::Series(s)) => Some(s),
                _ => {
                    self.error(
                        "unknown_series",
                        format!("on_close names a series; `{name}` is not one"),
                        order.span,
                    );
                    None
                }
            });
        if let Some(tag) = &order.tag
            && (tag.len() > 64 || !tag.chars().all(|c| c.is_ascii_graphic() || c == ' '))
        {
            self.error(
                "invalid_tag",
                "a tag is at most 64 plain characters",
                order.span,
            );
        }
        if order.size.kind == SizeKind::Risk && stop_loss.is_none() {
            self.error(
                "risk_size_needs_stop",
                "a risk size divides the risk by the stop distance, so the order needs a stop_loss",
                order.span,
            );
        }
        if order.size.kind == SizeKind::Risk
            && stop_loss
                .as_ref()
                .is_some_and(|s| s.kind == crate::tree::ExitKind::Money)
        {
            self.error(
                "risk_size_needs_price_stop",
                "a risk size needs a stop in points, a percent or at a price; a money stop already fixes the loss",
                order.span,
            );
        }
        let (size_kind, size) = size;
        let ir = OrderIr {
            side: order.side,
            instrument,
            size_kind,
            size,
            limit,
            trigger,
            leg,
            group,
            all_or_none: order.all_or_none,
            product,
            validity: order.validity.unwrap_or(Validity::Day),
            after,
            cancel_after,
            stop_loss,
            targets,
            trail,
            exit_at,
            on_close,
            tag: order.tag.clone(),
        };
        Some(St::Order(Box::new(ir), order.span))
    }

    fn order_leg(&mut self, order: &Order, ordinal: usize, scope: &Scope) -> Option<LegRef> {
        if let Some(name) = &order.leg {
            return self.named_leg(name, order.span, scope);
        }
        let leg = *self
            .strategy
            .unnamed_legs
            .get(&(self.strategy.rule_item, ordinal))?;
        let per = self.strategy.legs.get(leg).and_then(|d| d.per);
        Some(LegRef {
            leg,
            member: Self::current_member(per, scope),
        })
    }

    fn size(&mut self, order: &Order, scope: &Scope) -> (SizeKind, crate::ir::Ex) {
        let size = &order.size;
        let l = self.lower(&size.amount, scope);
        let span = size.amount.span;
        let ok = match size.kind {
            SizeKind::Lots | SizeKind::Units | SizeKind::Value => {
                self.expect(&l, Ty::Number, "the size", span)
            }
            SizeKind::Capital => {
                if self.strategy.capital.is_none() {
                    self.error(
                        "needs_capital",
                        "a capital size is a percent of `capital`; declare capital first",
                        span,
                    );
                }
                self.expect(&l, Ty::Percent, "a capital size", span)
            }
            SizeKind::Risk => {
                if l.ty == Ty::Percent && self.strategy.capital.is_none() {
                    self.error(
                        "needs_capital",
                        "a percent risk is of `capital`; declare capital first",
                        span,
                    );
                }
                matches!(l.ty, Ty::Number | Ty::Percent | Ty::Any)
                    || self.expect(&l, Ty::Number, "the risk", span)
            }
        };
        if ok && let Some(Value::Num(n)) = l.value() {
            if *n <= 0.0 {
                self.error("size_not_positive", "the size must be above zero", span);
            } else if size.kind == SizeKind::Lots && n.fract() != 0.0 {
                self.error("lots_not_whole", "lots are whole numbers", span);
            }
        }
        if size.kind == SizeKind::Risk
            && l.ty == Ty::Percent
            && let Some(capital) = self.strategy.capital
        {
            let money = crate::ir::Ex::Binary(
                crate::ir::BinOp::Mul,
                Box::new(l.ex),
                Box::new(crate::ir::Ex::Const(Value::Num(capital))),
            );
            return (size.kind, money);
        }
        (size.kind, l.ex)
    }

    fn price(&mut self, e: &crate::tree::Expr, what: &str, scope: &Scope) -> crate::ir::Ex {
        let l = self.lower(e, scope);
        if self.expect(&l, Ty::Number, what, e.span)
            && let Some(Value::Num(n)) = l.value()
            && *n <= 0.0
        {
            self.error(
                "price_not_positive",
                format!("{what} must be above zero"),
                e.span,
            );
        }
        l.ex
    }

    /// An exit spec; group specs are money or a percent of the group's entry value.
    pub(crate) fn spec(&mut self, spec: &ExitSpec, group: bool, scope: &Scope) -> SpecIr {
        let l = self.lower(&spec.value, scope);
        let span = spec.value.span;
        let want = if spec.kind == ExitKind::Percent {
            Ty::Percent
        } else {
            Ty::Number
        };
        let ok = if want == Ty::Percent && l.ty == Ty::Number && !l.is_zero() {
            self.error(
                "spec_needs_unit",
                "write 30% for a percent of the entry price, or add points or money after the number",
                span,
            );
            false
        } else {
            self.expect(&l, want, "the exit", span)
        };
        if group && matches!(spec.kind, ExitKind::Points | ExitKind::At) {
            self.error(
                "group_spec_kind",
                "a group exit is money (2000 money) or a percent of the group's entry value",
                span,
            );
        }
        if spec.follow && spec.kind != ExitKind::At {
            self.error(
                "follow_needs_at",
                "follow applies to a price: stop_loss at x follow",
                span,
            );
        }
        if ok
            && spec.kind != ExitKind::At
            && let Some(Value::Num(n)) = l.value()
            && *n <= 0.0
        {
            self.error(
                "spec_not_positive",
                "an exit distance must be above zero",
                span,
            );
        }
        SpecIr {
            kind: spec.kind,
            value: l.ex,
            follow: spec.follow,
        }
    }

    pub(crate) fn trail(&mut self, trail: &Trail, group: bool, scope: &Scope) -> TrailIr {
        TrailIr {
            distance: self.spec(&trail.distance, group, scope),
            step: trail.step.as_ref().map(|s| self.spec(s, group, scope)),
            after: trail.after.as_ref().map(|s| self.spec(s, group, scope)),
        }
    }
}
