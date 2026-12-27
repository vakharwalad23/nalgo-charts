//! Rules and statements.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::lexer::Tok;
use crate::tree::{Branch, Event, Rule, Stmt};

/// Words that start a statement.
const STMT_STARTS: &[&str] = &["set", "if", "for"];

fn starts_stmt(word: &str) -> bool {
    #[cfg(feature = "strategy")]
    if super::order::STMT_STARTS.contains(&word) {
        return true;
    }
    STMT_STARTS.contains(&word)
}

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
        let (word, span) = self.word("an event, such as bar")?;
        match word.as_str() {
            "bar" => Ok(Event::Bar {
                series: self.name("a series name")?.0,
            }),
            #[cfg(feature = "strategy")]
            _ => self.strategy_event(&word, span),
            #[cfg(not(feature = "strategy"))]
            _ => {
                self.diagnostics.error(
                    "unknown_event",
                    format!("unknown event `{word}`; an indicator's rules run `on bar`"),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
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
                && starts_stmt(w)
            {
                return;
            }
            self.advance();
        }
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let span = self.span();
        let (word, _) = self.word("a statement, such as set or if")?;
        match word.as_str() {
            "set" => {
                let (var, _) = self.name("a var name")?;
                self.expect_sym("=")?;
                Ok(Stmt::Set {
                    var,
                    value: self.expr()?,
                    span,
                })
            }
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
                #[cfg(feature = "strategy")]
                {
                    let body = self.body(&["end"])?;
                    self.expect_word("end")?;
                    Ok(Stmt::For {
                        var,
                        set,
                        body,
                        span,
                    })
                }
                #[cfg(not(feature = "strategy"))]
                self.fail("`to` and the last value of the loop")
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
            #[cfg(feature = "strategy")]
            _ => self.strategy_stmt(&word, span),
            #[cfg(not(feature = "strategy"))]
            _ => {
                self.diagnostics.error(
                    "unknown_statement",
                    format!("expected a statement (set, if, for), found `{word}`"),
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
}
