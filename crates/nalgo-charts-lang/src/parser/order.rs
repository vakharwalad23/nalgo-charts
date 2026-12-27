//! The statements and events of a strategy: orders and their options, exits and trails.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::lexer::Tok;
use crate::tree::{
    Change, Duration, Event, ExitKind, ExitReason, ExitSpec, ExitTarget, Order, Price, Quantity,
    QuantityKind, Side, Size, SizeKind, Stmt, Target, Trail, Validity,
};

/// Words that start a statement only a strategy has.
pub(super) const STMT_STARTS: &[&str] = &[
    "buy",
    "sell",
    "exit",
    "cancel",
    "modify",
    "protect",
    "resolve",
    "notify",
    "stop_entries",
    "stop_strategy",
];

impl Parser {
    /// The events only a strategy has.
    pub(super) fn strategy_event(&mut self, word: &str, span: Span) -> PResult<Event> {
        match word {
            "tick" => Ok(Event::Tick {
                instrument: self.name("an instrument or selector name")?.0,
            }),
            "time" => {
                let at = self.expr()?;
                let grace = if self.eat_word("grace") {
                    let Tok::Duration(value, unit) = self.peek().tok else {
                        return self.fail("a duration such as 5m");
                    };
                    self.advance();
                    Some(Duration { value, unit })
                } else {
                    None
                };
                Ok(Event::Time { at, grace })
            }
            "every" => {
                let Tok::Duration(value, unit) = self.peek().tok else {
                    return self.fail("a duration such as 5m");
                };
                self.advance();
                Ok(Event::Every {
                    every: Duration { value, unit },
                })
            }
            "start" => Ok(Event::Start),
            "day_start" => Ok(Event::DayStart),
            "day_end" => Ok(Event::DayEnd),
            "breach" => Ok(Event::Breach),
            "fill" => Ok(Event::Fill {
                leg: self.leg_selector()?,
            }),
            "reject" => Ok(Event::Reject {
                leg: self.leg_selector()?,
            }),
            "cancel" => Ok(Event::Cancel {
                leg: self.leg_selector()?,
            }),
            "exit" => {
                let leg = self.leg_selector()?;
                let reason = if self.eat_word("reason") {
                    let (reason, at) = self.word("an exit reason")?;
                    match ExitReason::ALL.iter().find(|r| r.word() == reason) {
                        Some(r) => Some(*r),
                        None => {
                            self.diagnostics.error(
                                "unknown_exit_reason",
                                format!(
                                    "unknown exit reason `{reason}`; use stop, target, trail, \
                                     time, signal, square_off, risk, group or external"
                                ),
                                at,
                                "",
                            );
                            return Err(Bail);
                        }
                    }
                } else {
                    None
                };
                Ok(Event::Exit { leg, reason })
            }
            _ => {
                self.diagnostics.error(
                    "unknown_event",
                    format!(
                        "unknown event `{word}`; use bar, tick, time, every, start, day_start, \
                         day_end, fill, exit, reject, cancel or breach"
                    ),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
    }

    /// The statements only a strategy has.
    pub(super) fn strategy_stmt(&mut self, word: &str, span: Span) -> PResult<Stmt> {
        match word {
            "buy" => Ok(Stmt::Order(Box::new(self.order(Side::Buy, span)?))),
            "sell" => Ok(Stmt::Order(Box::new(self.order(Side::Sell, span)?))),
            "exit" => self.exit_stmt(span),
            "cancel" => Ok(Stmt::Cancel {
                leg: self.expr()?,
                span,
            }),
            "modify" => self.modify(span),
            "protect" => self.protect(span),
            "resolve" => Ok(Stmt::Resolve {
                selector: self.name("a selector name")?.0,
                span,
            }),
            "notify" => Ok(Stmt::Notify {
                text: self.string("the message in quotes")?.0,
                span,
            }),
            "stop_entries" => Ok(Stmt::StopEntries { span }),
            "stop_strategy" => Ok(Stmt::StopStrategy { span }),
            _ => {
                self.diagnostics.error(
                    "unknown_statement",
                    format!(
                        "expected a statement (buy, sell, exit, cancel, modify, protect, resolve, \
                         set, notify, stop_entries, stop_strategy, if, for), found `{word}`"
                    ),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
    }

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
                    .replace(Duration { value, unit })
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

    /// `at price [follow]`, `n points`, `n money`, or a percent.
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
        } else if self.eat_word("money") || self.eat_word("inr") {
            // `inr` is the older word
            ExitKind::Money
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

    fn leg_selector(&mut self) -> PResult<String> {
        if self.eat_word("any") {
            return Ok("any".to_owned());
        }
        Ok(self.name("a leg or group name, or `any`")?.0)
    }

    fn exit_stmt(&mut self, span: Span) -> PResult<Stmt> {
        let target = if self.eat_word("all") {
            ExitTarget::All
        } else {
            ExitTarget::Named {
                target: self.expr()?,
            }
        };
        let limit = if self.eat_word("limit") {
            Some(self.expr()?)
        } else {
            self.eat_word("market");
            None
        };
        let qty = if self.eat_word("qty") {
            let amount = self.expr()?;
            let kind = if self.eat_word("lots") {
                QuantityKind::Lots
            } else if self.eat_word("units") {
                QuantityKind::Units
            } else {
                QuantityKind::Percent
            };
            Some(Quantity { kind, amount })
        } else {
            None
        };
        Ok(Stmt::Exit {
            target,
            limit,
            qty,
            span,
        })
    }

    fn modify(&mut self, span: Span) -> PResult<Stmt> {
        let leg = self.expr()?;
        let mut changes = Vec::new();
        loop {
            if self.eat_word("stop_loss") {
                changes.push(Change::StopLoss {
                    spec: self.exit_spec(true)?,
                });
            } else if self.eat_word("target") {
                changes.push(Change::Target {
                    spec: self.exit_spec(true)?,
                });
            } else if self.eat_word("trail") {
                changes.push(Change::Trail {
                    trail: self.trail()?,
                });
            } else if self.eat_word("limit") {
                changes.push(Change::Limit {
                    price: self.expr()?,
                });
            } else {
                break;
            }
        }
        if changes.is_empty() {
            return self.fail("stop_loss, target, trail or limit after the leg");
        }
        Ok(Stmt::Modify { leg, changes, span })
    }

    fn protect(&mut self, span: Span) -> PResult<Stmt> {
        let group = self.expr()?;
        let (mut stop_loss, mut target, mut trail) = (None, None, None);
        loop {
            let at = self.span();
            if self.eat_word("stop_loss") {
                let filled = stop_loss.replace(Box::new(self.exit_spec(false)?));
                self.check_once(filled.is_some(), "stop_loss", at);
            } else if self.eat_word("target") {
                let filled = target.replace(Box::new(self.exit_spec(false)?));
                self.check_once(filled.is_some(), "target", at);
            } else if self.eat_word("trail") {
                let filled = trail.replace(Box::new(self.trail()?));
                self.check_once(filled.is_some(), "trail", at);
            } else {
                break;
            }
        }
        if stop_loss.is_none() && target.is_none() && trail.is_none() {
            return self.fail("stop_loss, target or trail after the group");
        }
        Ok(Stmt::Protect {
            group,
            stop_loss,
            target,
            trail,
            span,
        })
    }
}
