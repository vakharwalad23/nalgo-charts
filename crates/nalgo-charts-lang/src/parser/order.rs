//! Orders and their options: size, price, exits and trails.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::lexer::Tok;
use crate::tree::{
    ExitKind, ExitSpec, Order, Price, Side, Size, SizeKind, Target, Trail, Validity,
};

impl Parser {
    pub(super) fn order(&mut self, side: Side, span: Span) -> PResult<Order> {
        let instrument = self.expr()?;
        let size = self.size()?;
        let price = self.price()?.unwrap_or(Price::Market);
        let mut order = Order {
            side,
            instrument,
            size,
            price,
            leg: None,
            group: None,
            all_or_none: false,
            product: None,
            validity: None,
            after: None,
            cancel_after: None,
            stop_loss: None,
            targets: Vec::new(),
            trail: None,
            exit_at: None,
            on_close: None,
            tag: None,
            span,
        };
        loop {
            let at = self.span();
            if self.eat_word("as") {
                let filled = order.leg.replace(self.name("a leg name")?.0).is_some();
                self.check_once(filled, "as", at);
            } else if self.eat_word("group") {
                let filled = order.group.replace(self.name("a group name")?.0).is_some();
                self.check_once(filled, "group", at);
                order.all_or_none = self.eat_word("all_or_none") || order.all_or_none;
            } else if self.eat_word("product") {
                let filled = order.product.replace(self.product()?).is_some();
                self.check_once(filled, "product", at);
            } else if self.eat_word("validity") {
                let (word, w_at) = self.word("day or ioc")?;
                let validity = match word.as_str() {
                    "day" => Validity::Day,
                    "ioc" => Validity::Ioc,
                    _ => {
                        self.diagnostics.error(
                            "unexpected_token",
                            format!("validity is day or ioc, found `{word}`"),
                            w_at,
                            "",
                        );
                        return Err(Bail);
                    }
                };
                let filled = order.validity.replace(validity).is_some();
                self.check_once(filled, "validity", at);
            } else if self.is_word("after") && self.is_word_at(2, "filled") {
                self.advance();
                let (leg, _) = self.name("a leg name")?;
                self.expect_word("filled")?;
                let filled = order.after.replace(leg).is_some();
                self.check_once(filled, "after", at);
            } else if self.eat_word("cancel_after") {
                let Tok::Duration(value, unit) = self.peek().tok else {
                    return self.fail("a duration such as 2m");
                };
                self.advance();
                let filled = order
                    .cancel_after
                    .replace(crate::tree::Duration { value, unit })
                    .is_some();
                self.check_once(filled, "cancel_after", at);
            } else if self.eat_word("stop_loss") {
                let filled = order.stop_loss.replace(self.exit_spec(true)?).is_some();
                self.check_once(filled, "stop_loss", at);
            } else if self.eat_word("target") {
                let spec = self.exit_spec(true)?;
                let exit = if self.eat_word("qty") {
                    Some(self.expr()?)
                } else {
                    None
                };
                order.targets.push(Target { spec, exit });
            } else if self.eat_word("trail") {
                let filled = order.trail.replace(self.trail()?).is_some();
                self.check_once(filled, "trail", at);
            } else if self.eat_word("exit_at") {
                let filled = order.exit_at.replace(self.expr()?).is_some();
                self.check_once(filled, "exit_at", at);
            } else if self.eat_word("on_close") {
                let filled = order
                    .on_close
                    .replace(self.name("a series name")?.0)
                    .is_some();
                self.check_once(filled, "on_close", at);
            } else if self.eat_word("tag") {
                let filled = order
                    .tag
                    .replace(self.string("the tag in quotes")?.0)
                    .is_some();
                self.check_once(filled, "tag", at);
            } else {
                break;
            }
        }
        Ok(order)
    }

    pub(super) fn check_once(&mut self, filled: bool, what: &str, at: Span) {
        if filled {
            self.duplicate(&format!("`{what}`"), at);
        }
    }

    fn size(&mut self) -> PResult<Size> {
        for (word, kind) in [
            ("value", SizeKind::Value),
            ("capital", SizeKind::Capital),
            ("risk", SizeKind::Risk),
        ] {
            if self.eat_word(word) {
                return Ok(Size {
                    kind,
                    amount: self.expr()?,
                });
            }
        }
        let amount = self.expr()?;
        let kind = if self.eat_word("lots") {
            SizeKind::Lots
        } else if self.eat_word("units") {
            SizeKind::Units
        } else {
            return self.fail("`lots` or `units` after the size (or write value, capital or risk)");
        };
        Ok(Size { kind, amount })
    }

    fn price(&mut self) -> PResult<Option<Price>> {
        if self.eat_word("market") {
            return Ok(Some(Price::Market));
        }
        if self.eat_word("limit") {
            return Ok(Some(Price::Limit {
                price: self.expr()?,
            }));
        }
        if self.eat_word("stop") {
            let trigger = self.expr()?;
            let limit = if self.eat_word("limit") {
                Some(self.expr()?)
            } else {
                None
            };
            return Ok(Some(Price::Stop { trigger, limit }));
        }
        Ok(None)
    }

    /// `at price [follow]`, `n points`, `n inr`, or a percent.
    pub(super) fn exit_spec(&mut self, allow_at: bool) -> PResult<ExitSpec> {
        if allow_at && self.eat_word("at") {
            let value = self.expr()?;
            let follow = self.eat_word("follow");
            return Ok(ExitSpec {
                kind: ExitKind::At,
                value,
                follow,
            });
        }
        let value = self.expr()?;
        let kind = if self.eat_word("points") {
            ExitKind::Points
        } else if self.eat_word("inr") {
            ExitKind::Inr
        } else {
            ExitKind::Percent
        };
        Ok(ExitSpec {
            kind,
            value,
            follow: false,
        })
    }

    pub(super) fn trail(&mut self) -> PResult<Trail> {
        let distance = self.exit_spec(false)?;
        let mut trail = Trail {
            distance,
            step: None,
            after: None,
        };
        loop {
            let at = self.span();
            if self.eat_word("step") {
                let filled = trail.step.replace(self.exit_spec(false)?).is_some();
                self.check_once(filled, "step", at);
            } else if self.is_word("after") && !self.is_word_at(2, "filled") {
                self.advance();
                let filled = trail.after.replace(self.exit_spec(false)?).is_some();
                self.check_once(filled, "after", at);
            } else {
                return Ok(trail);
            }
        }
    }
}
