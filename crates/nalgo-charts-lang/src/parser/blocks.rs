//! The schedule and risk blocks.

use super::{Bail, PResult, Parser};
use crate::lexer::Tok;
use crate::tree::{BreachAction, Duration, Item, RiskEntry, RiskLimit, ScheduleEntry, Weekday};

impl Parser {
    fn block_end(&mut self, entry: impl Fn(&mut Self) -> PResult<()>) -> PResult<()> {
        loop {
            if self.at_end() {
                return self.fail("`end`");
            }
            if self.eat_word("end") {
                return Ok(());
            }
            let before = self.pos;
            if entry(self).is_err() {
                if self.pos == before {
                    self.advance();
                }
                // Skip to the next line start inside the block
                let line = self.prev_span().line;
                while !self.at_end() && self.span().line == line && !self.is_word("end") {
                    self.advance();
                }
            }
        }
    }

    pub(super) fn schedule(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let entries = std::cell::RefCell::new(Vec::new());
        self.block_end(|p| {
            for text in p.take_comments() {
                entries.borrow_mut().push(ScheduleEntry::Comment { text });
            }
            if p.is_word("end") {
                return Ok(());
            }
            let entry = p.schedule_entry()?;
            entries.borrow_mut().push(entry);
            Ok(())
        })?;
        Ok(Item::Schedule {
            entries: entries.into_inner(),
            span: start,
        })
    }

    fn schedule_entry(&mut self) -> PResult<ScheduleEntry> {
        let span = self.span();
        let (word, _) = self.word("days, entries, square_off, skip or only")?;
        match word.as_str() {
            "days" => {
                let mut days = Vec::new();
                loop {
                    let (day, at) = self.word("a weekday: mon, tue, wed, thu, fri, sat or sun")?;
                    match Weekday::ALL.iter().find(|d| d.word() == day) {
                        Some(d) => days.push(*d),
                        None => {
                            self.diagnostics.error(
                                "unknown_weekday",
                                format!("unknown weekday `{day}`; use mon to sun"),
                                at,
                                "",
                            );
                        }
                    }
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                Ok(ScheduleEntry::Days { days, span })
            }
            "entries" => {
                let from = self.expr()?;
                self.expect_word("to")?;
                let to = self.expr()?;
                Ok(ScheduleEntry::Entries { from, to, span })
            }
            "square_off" => Ok(ScheduleEntry::SquareOff {
                at: self.expr()?,
                span,
            }),
            "skip" | "only" => {
                let only = word == "only";
                if !only && self.eat_word("dates") {
                    let mut dates = Vec::new();
                    loop {
                        if let Tok::Date(date) = &self.peek().tok {
                            dates.push(date.clone());
                            self.advance();
                        } else {
                            return self.fail("a date YYYY-MM-DD");
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    return Ok(ScheduleEntry::SkipDates { dates, span });
                }
                self.expect_word("expiry_day")?;
                self.expect_word("of")?;
                let (of, _) = self.name("an underlying or selector name")?;
                Ok(ScheduleEntry::ExpiryDay { only, of, span })
            }
            _ => {
                self.diagnostics.error(
                    "unexpected_token",
                    format!(
                        "expected days, entries, square_off, skip or only in a schedule, found \
                         `{word}`"
                    ),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
    }

    pub(super) fn risk(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let entries = std::cell::RefCell::new(Vec::new());
        self.block_end(|p| {
            for text in p.take_comments() {
                entries.borrow_mut().push(RiskEntry::Comment { text });
            }
            if p.is_word("end") {
                return Ok(());
            }
            let entry = p.risk_entry()?;
            entries.borrow_mut().push(entry);
            Ok(())
        })?;
        Ok(Item::Risk {
            entries: entries.into_inner(),
            span: start,
        })
    }

    fn risk_entry(&mut self) -> PResult<RiskEntry> {
        let span = self.span();
        let (word, _) = self.word("a risk limit")?;
        if let Some(limit) = RiskLimit::ALL.iter().find(|l| l.word() == word) {
            return Ok(RiskEntry::Limit {
                limit: *limit,
                value: self.expr()?,
                span,
            });
        }
        match word.as_str() {
            "cooldown" => {
                let Tok::Duration(value, unit) = self.peek().tok else {
                    return self.fail("a duration such as 15m");
                };
                self.advance();
                self.expect_word("after")?;
                self.expect_word("loss")?;
                Ok(RiskEntry::Cooldown {
                    wait: Duration { value, unit },
                    span,
                })
            }
            "lock_profit" => {
                let lock = self.expr()?;
                self.expect_word("after")?;
                let after = self.expr()?;
                Ok(RiskEntry::LockProfit { lock, after, span })
            }
            "trail_profit" => {
                let step = self.expr()?;
                self.expect_word("per")?;
                let per = self.expr()?;
                Ok(RiskEntry::TrailProfit { step, per, span })
            }
            "on_breach" => {
                let (action, at) = self.word("stop_day, stop_entries or stop_strategy")?;
                let action = match action.as_str() {
                    "stop_day" => BreachAction::StopDay,
                    "stop_entries" => BreachAction::StopEntries,
                    "stop_strategy" => BreachAction::StopStrategy,
                    _ => {
                        self.diagnostics.error(
                            "unexpected_token",
                            format!(
                                "on_breach takes stop_day, stop_entries or stop_strategy, found \
                                 `{action}`"
                            ),
                            at,
                            "",
                        );
                        return Err(Bail);
                    }
                };
                Ok(RiskEntry::OnBreach { action, span })
            }
            _ => {
                self.diagnostics.error(
                    "unexpected_token",
                    format!(
                        "expected a risk limit (max_loss_day, max_profit_day, max_loss_total, \
                         max_trades_day, max_open_legs, max_consecutive_losses, cooldown, \
                         lock_profit, trail_profit, on_breach), found `{word}`"
                    ),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
    }
}
