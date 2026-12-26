//! Top-level items: declarations, and the dispatch to blocks and rules.

use super::{Bail, PResult, Parser};
use crate::lexer::{DurationUnit, Tok};
use crate::tree::{Input, Item, Timeframe, TypeName, Var};

impl Parser {
    pub(crate) fn item(&mut self) -> PResult<Item> {
        let start = self.span();
        let (word, _) = self.word("a declaration or `on`")?;
        match word.as_str() {
            "description" => {
                let (text, _) = self.string("the description in quotes")?;
                Ok(Item::Description { text, span: start })
            }
            "input" => self.input(start),
            "series" => self.series(start),
            "let" => {
                let (name, _) = self.name("the name")?;
                self.expect_sym("=")?;
                let value = self.expr()?;
                Ok(Item::Let {
                    name,
                    value,
                    span: start,
                })
            }
            "define" => self.define(start),
            "var" => self.var(start),
            "on" => Ok(Item::Rule(self.rule(start)?)),
            "overlay" | "pane" | "plot" | "hline" | "fill" | "marker" | "background" => {
                self.chart_item(&word, start)
            }
            #[cfg(feature = "strategy")]
            "capital" | "product" | "instrument" | "future" | "option" | "universe"
            | "schedule" | "risk" | "use" => self.strategy_item(&word, start),
            "indicator" | "strategy" => {
                self.diagnostics.error(
                    "duplicate_first_line",
                    "a text holds one script, and only its first line names it",
                    start,
                    "",
                );
                Err(Bail)
            }
            _ => {
                self.diagnostics.error(
                    "unexpected_token",
                    format!(
                        "expected a declaration (input, series, let, var, plot, ...) or a \
                         rule (`on ...`), found `{word}`"
                    ),
                    start,
                    "",
                );
                Err(Bail)
            }
        }
    }

    fn input(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the input name")?;
        self.expect_sym("=")?;
        let default = self.expr()?;
        let mut input = Input {
            name,
            default,
            min: None,
            max: None,
            step: None,
            choices: Vec::new(),
            span: start,
        };
        loop {
            let at = self.span();
            let slot = if self.eat_word("min") {
                &mut input.min
            } else if self.eat_word("max") {
                &mut input.max
            } else if self.eat_word("step") {
                &mut input.step
            } else if self.eat_word("choices") {
                if !input.choices.is_empty() {
                    self.duplicate("choices", at);
                }
                loop {
                    let (choice, _) = self.string("a choice in quotes")?;
                    input.choices.push(choice);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                continue;
            } else {
                break;
            };
            let filled = slot.is_some();
            *slot = Some(self.expr()?);
            if filled {
                self.duplicate("input bound", at);
            }
        }
        Ok(Item::Input(input))
    }

    pub(crate) fn duplicate(&mut self, what: &str, span: crate::diag::Span) {
        self.diagnostics.error(
            "duplicate_option",
            format!("{what} is given twice"),
            span,
            "",
        );
    }

    fn series(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the series name")?;
        self.expect_sym("=")?;
        let (source, _) = self.name("what the series is built from")?;
        self.expect_word("every")?;
        let timeframe = self.timeframe()?;
        Ok(Item::Series {
            name,
            source,
            timeframe,
            span: start,
        })
    }

    fn timeframe(&mut self) -> PResult<Timeframe> {
        let span = self.span();
        if self.eat_word("tick") {
            return Ok(Timeframe::TICK);
        }
        let timeframe = match self.peek().tok {
            Tok::BarLength(timeframe) => timeframe,
            Tok::Duration(n, unit) => match unit {
                DurationUnit::Seconds => Timeframe::Seconds { n },
                DurationUnit::Minutes => Timeframe::Minutes { n },
                DurationUnit::Hours => Timeframe::Hours { n },
                DurationUnit::Days => Timeframe::Days { n },
                DurationUnit::Weeks => Timeframe::Weeks { n },
                DurationUnit::Months => Timeframe::Months { n },
            },
            _ => return self.fail(&format!("a timeframe: {}", Timeframe::WRITTEN)),
        };
        self.advance();
        if timeframe.is_valid() {
            return Ok(timeframe);
        }
        self.diagnostics.error(
            "invalid_timeframe",
            format!("a timeframe is {}", Timeframe::WRITTEN),
            span,
            "",
        );
        Err(Bail)
    }

    fn define(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the function name")?;
        self.expect_sym("(")?;
        let mut params = Vec::new();
        if !self.is_sym(")") {
            loop {
                let (param, _) = self.name("a parameter name")?;
                params.push(param);
                if !self.eat_sym(",") {
                    break;
                }
            }
        }
        self.expect_sym(")")?;
        self.expect_sym("=")?;
        let body = self.expr()?;
        Ok(Item::Define {
            name,
            params,
            body,
            span: start,
        })
    }

    fn var(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the var name")?;
        let ty = if self.eat_sym(":") {
            let (word, span) = self.word("a type")?;
            match TypeName::ALL.iter().find(|t| t.word() == word) {
                Some(ty) => Some(*ty),
                None => {
                    let words: Vec<&str> = TypeName::ALL.iter().map(|t| t.word()).collect();
                    self.diagnostics.error(
                        "unknown_type",
                        format!("unknown type `{word}`; use {}", words.join(", ")),
                        span,
                        "",
                    );
                    return Err(Bail);
                }
            }
        } else {
            None
        };
        self.expect_sym("=")?;
        let initial = self.expr()?;
        #[cfg_attr(not(feature = "strategy"), expect(unused_mut))]
        let mut daily = self.eat_word("daily");
        #[cfg(feature = "strategy")]
        let per = if self.eat_word("per") {
            Some(self.name("a universe name")?.0)
        } else {
            None
        };
        #[cfg(feature = "strategy")]
        {
            daily |= self.eat_word("daily");
        }
        Ok(Item::Var(Var {
            name,
            ty,
            initial,
            daily,
            #[cfg(feature = "strategy")]
            per,
            span: start,
        }))
    }
}
