//! Rules and statements.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::lexer::Tok;
use crate::tree::{
    Branch, Change, Event, ExitReason, ExitTarget, Quantity, QuantityKind, Rule, Side, Stmt,
};

/// Words that start a statement.
const STMT_STARTS: &[&str] = &[
    "buy",
    "sell",
    "exit",
    "cancel",
    "modify",
    "protect",
    "resolve",
    "set",
    "notify",
    "stop_entries",
    "stop_strategy",
    "if",
    "for",
];

impl Parser {
    pub(crate) fn rule(&mut self, start: Span) -> PResult<Rule> {
        let event = self.event()?;
        let when = if self.eat_word("when") {
            Some(self.expr()?)
        } else {
            None
        };
        let body = self.body(&["end"])?;
        self.expect_word("end")?;
        Ok(Rule {
            event,
            when,
            body,
            span: start,
        })
    }

    fn event(&mut self) -> PResult<Event> {
        let (word, span) = self.word("an event: bar, tick, time, every, start, ...")?;
        match word.as_str() {
            "bar" => Ok(Event::Bar {
                series: self.name("a series name")?.0,
            }),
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
                    Some(crate::tree::Duration { value, unit })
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
                    every: crate::tree::Duration { value, unit },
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

    fn leg_selector(&mut self) -> PResult<String> {
        if self.eat_word("any") {
            return Ok("any".to_owned());
        }
        Ok(self.name("a leg or group name, or `any`")?.0)
    }

    /// Statements until one of `stops` (not consumed).
    pub(crate) fn body(&mut self, stops: &[&str]) -> PResult<Vec<Stmt>> {
        self.enter()?;
        let mut body = Vec::new();
        loop {
            for text in self.take_comments() {
                body.push(Stmt::Comment { text });
            }
            if stops.iter().any(|s| self.is_word(s)) {
                break;
            }
            if self.at_end() {
                self.leave();
                return self.fail("`end`");
            }
            let before = self.pos;
            match self.stmt() {
                Ok(stmt) => body.push(stmt),
                Err(Bail) => {
                    if self.pos == before {
                        self.advance();
                    }
                    self.recover_stmt(stops);
                }
            }
        }
        self.leave();
        Ok(body)
    }

    fn recover_stmt(&mut self, stops: &[&str]) {
        loop {
            if self.at_end() || stops.iter().any(|s| self.is_word(s)) {
                return;
            }
            if let Tok::Word(w) = &self.peek().tok
                && STMT_STARTS.contains(&w.as_str())
            {
                return;
            }
            self.advance();
        }
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let span = self.span();
        let (word, _) = self.word("a statement: buy, sell, exit, if, set, ...")?;
        match word.as_str() {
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
            "set" => {
                let (var, _) = self.name("a var name")?;
                self.expect_sym("=")?;
                Ok(Stmt::Set {
                    var,
                    value: self.expr()?,
                    span,
                })
            }
            "notify" => Ok(Stmt::Notify {
                text: self.string("the message in quotes")?.0,
                span,
            }),
            "stop_entries" => Ok(Stmt::StopEntries { span }),
            "stop_strategy" => Ok(Stmt::StopStrategy { span }),
            "if" => self.if_stmt(span),
            "for" => {
                let (var, _) = self.name("a loop variable name")?;
                self.expect_word("in")?;
                let set = self.expr()?;
                if self.eat_word("to") {
                    let to = self.expr()?;
                    let body = self.body(&["end"])?;
                    self.expect_word("end")?;
                    return Ok(Stmt::Count {
                        var,
                        from: set,
                        to,
                        body,
                        span,
                    });
                }
                let body = self.body(&["end"])?;
                self.expect_word("end")?;
                Ok(Stmt::For {
                    var,
                    set,
                    body,
                    span,
                })
            }
            "on" => {
                self.diagnostics.error(
                    "unclosed_block",
                    "a new rule starts before the previous one ends; add `end` above this line",
                    span,
                    "",
                );
                Err(Bail)
            }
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

    fn if_stmt(&mut self, span: Span) -> PResult<Stmt> {
        let mut branches = Vec::new();
        let condition = self.expr()?;
        self.expect_word("then")?;
        let body = self.body(&["elif", "else", "end"])?;
        branches.push(Branch { condition, body });
        let mut otherwise = None;
        loop {
            if self.eat_word("elif") {
                let condition = self.expr()?;
                self.expect_word("then")?;
                let body = self.body(&["elif", "else", "end"])?;
                branches.push(Branch { condition, body });
            } else if self.eat_word("else") {
                otherwise = Some(self.body(&["end"])?);
                self.expect_word("end")?;
                break;
            } else {
                self.expect_word("end")?;
                break;
            }
        }
        Ok(Stmt::If {
            branches,
            otherwise,
            span,
        })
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
