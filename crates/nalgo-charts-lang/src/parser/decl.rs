//! Top-level items: declarations, and the dispatch to blocks and rules.

use super::{Bail, PResult, Parser};
use crate::lexer::{DurationUnit, Tok};
use crate::tree::{
    Expiry, Expr, ExprKind, Input, Item, PremiumSide, Product, Right, Strike, Timeframe, TypeName,
    UniverseSource, Var,
};

impl Parser {
    pub(crate) fn item(&mut self) -> PResult<Item> {
        let start = self.span();
        let (word, _) = self.word("a declaration or `on`")?;
        match word.as_str() {
            "description" => {
                let (text, _) = self.string("the description in quotes")?;
                Ok(Item::Description { text, span: start })
            }
            "capital" => {
                let value = self.expr()?;
                Ok(Item::Capital {
                    span: start.to(value.span),
                    value,
                })
            }
            "product" => {
                let product = self.product()?;
                Ok(Item::Product {
                    product,
                    span: start,
                })
            }
            "input" => self.input(start),
            "instrument" => {
                let (name, _) = self.name("the instrument name")?;
                self.expect_sym("=")?;
                let (key, _) = self.string("the instrument key in quotes")?;
                Ok(Item::Instrument {
                    name,
                    key,
                    span: start,
                })
            }
            "future" => {
                let (name, _) = self.name("the future name")?;
                self.expect_sym("=")?;
                let (underlying, _) = self.name("the underlying instrument name")?;
                let expiry = self.expiry()?;
                Ok(Item::Future {
                    name,
                    underlying,
                    expiry,
                    span: start,
                })
            }
            "option" => self.option(start),
            "universe" => self.universe(start),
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
            "schedule" => self.schedule(start),
            "risk" => self.risk(start),
            "on" => Ok(Item::Rule(self.rule(start)?)),
            "overlay" | "pane" | "plot" | "hline" | "fill" | "marker" | "background" | "use" => {
                self.chart_item(&word, start)
            }
            "strategy" | "indicator" => {
                self.diagnostics.error(
                    "duplicate_strategy",
                    "a text holds one strategy or indicator; its first line is the only `strategy` or `indicator` line",
                    start,
                    "",
                );
                Err(Bail)
            }
            _ => {
                self.diagnostics.error(
                    "unexpected_token",
                    format!(
                        "expected a declaration (input, instrument, series, let, plot, ...) or a \
                         rule (`on ...`), found `{word}`"
                    ),
                    start,
                    "",
                );
                Err(Bail)
            }
        }
    }

    pub(crate) fn product(&mut self) -> PResult<Product> {
        let (word, span) = self.word("a product")?;
        Product::ALL
            .iter()
            .find(|p| p.word() == word)
            .copied()
            .ok_or_else(|| {
                self.diagnostics.error(
                    "unknown_product",
                    format!(
                        "unknown product `{word}`; use intraday, delivery, carryforward or mtf"
                    ),
                    span,
                    "",
                );
                Bail
            })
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

    fn expiry(&mut self) -> PResult<Expiry> {
        self.expect_word("expiry")?;
        let (word, span) = self.word("weekly, monthly, nearest or date")?;
        match word.as_str() {
            "weekly" => Ok(Expiry::Weekly {
                n: self.count("which expiry, 0 for the nearest")?,
            }),
            "monthly" => Ok(Expiry::Monthly {
                n: self.count("which expiry, 0 for the nearest")?,
            }),
            "nearest" => Ok(Expiry::Nearest {
                n: self.count("which expiry, 0 for the nearest")?,
            }),
            "date" => {
                if let Tok::Date(date) = &self.peek().tok {
                    let date = date.clone();
                    self.advance();
                    return Ok(Expiry::Date { date });
                }
                self.fail("a date YYYY-MM-DD")
            }
            _ => {
                self.diagnostics.error(
                    "unexpected_token",
                    format!("expected weekly, monthly, nearest or date, found `{word}`"),
                    span,
                    "",
                );
                Err(Bail)
            }
        }
    }

    fn option(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the option name")?;
        self.expect_sym("=")?;
        let (underlying, _) = self.name("the underlying instrument name")?;
        let expiry = self.expiry()?;
        self.expect_word("strike")?;
        let strike = self.strike()?;
        let right = if self.eat_word("call") {
            Right::Call
        } else if self.eat_word("put") {
            Right::Put
        } else {
            return self.fail("`call` or `put`");
        };
        Ok(Item::Option {
            name,
            underlying,
            expiry,
            strike,
            right,
            span: start,
        })
    }

    fn strike(&mut self) -> PResult<Strike> {
        if self.eat_word("atm") {
            let offset = if self.eat_sym("+") {
                self.expr()?
            } else if self.is_sym("-") {
                let minus = self.advance().span;
                let operand = self.expr()?;
                Expr {
                    span: minus.to(operand.span),
                    kind: ExprKind::Unary {
                        op: crate::tree::UnaryOp::Neg,
                        operand: Box::new(operand),
                    },
                }
            } else {
                Expr::new(ExprKind::Number { value: 0.0 })
            };
            return Ok(Strike::Atm { offset });
        }
        if self.eat_word("itm") {
            return Ok(Strike::Itm { n: self.expr()? });
        }
        if self.eat_word("otm") {
            return Ok(Strike::Otm { n: self.expr()? });
        }
        if self.eat_word("points") {
            return Ok(Strike::Points {
                value: self.expr()?,
            });
        }
        if self.eat_word("percent") {
            return Ok(Strike::Percent {
                value: self.expr()?,
            });
        }
        if self.eat_word("delta") {
            return Ok(Strike::Delta {
                value: self.expr()?,
            });
        }
        if self.eat_word("premium") {
            let side = if self.eat_word("below") {
                Some(PremiumSide::Below)
            } else if self.eat_word("above") {
                Some(PremiumSide::Above)
            } else {
                None
            };
            return Ok(Strike::Premium {
                value: self.expr()?,
                side,
            });
        }
        Ok(Strike::Strike {
            value: self.expr()?,
        })
    }

    fn universe(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the universe name")?;
        self.expect_sym("=")?;
        let source = if self.eat_word("members") {
            let (index, _) = self.string("the index key in quotes")?;
            UniverseSource::Members { index }
        } else {
            let mut keys = Vec::new();
            loop {
                let (key, _) = self.string("an instrument key in quotes")?;
                keys.push(key);
                if !self.eat_sym(",") {
                    break;
                }
            }
            UniverseSource::List { keys }
        };
        Ok(Item::Universe {
            name,
            source,
            span: start,
        })
    }

    fn series(&mut self, start: crate::diag::Span) -> PResult<Item> {
        let (name, _) = self.name("the series name")?;
        self.expect_sym("=")?;
        let (source, _) = self.name("an instrument, selector or universe name")?;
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
                    self.diagnostics.error(
                        "unknown_type",
                        format!(
                            "unknown type `{word}`; use number, percent, bool, time, duration, \
                             date, text or instrument"
                        ),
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
        let daily = self.eat_word("daily");
        let per = if self.eat_word("per") {
            Some(self.name("a universe name")?.0)
        } else {
            None
        };
        let daily = daily || self.eat_word("daily");
        Ok(Item::Var(Var {
            name,
            ty,
            initial,
            daily,
            per,
            span: start,
        }))
    }
}
