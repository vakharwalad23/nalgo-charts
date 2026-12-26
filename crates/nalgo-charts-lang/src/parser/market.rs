//! What a strategy trades: products, instruments, selectors and universes.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::lexer::Tok;
use crate::tree::{
    Expiry, Expr, ExprKind, Item, PremiumSide, Product, Right, Strike, UniverseSource,
};

impl Parser {
    /// The items only a strategy has.
    pub(super) fn strategy_item(&mut self, word: &str, start: Span) -> PResult<Item> {
        match word {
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
            "schedule" => self.schedule(start),
            "risk" => self.risk(start),
            _ => self.use_indicator(start),
        }
    }

    pub(super) fn expiry(&mut self) -> PResult<Expiry> {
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

    pub(super) fn option(&mut self, start: Span) -> PResult<Item> {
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

    pub(super) fn universe(&mut self, start: Span) -> PResult<Item> {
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

    pub(super) fn product(&mut self) -> PResult<Product> {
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

    fn use_indicator(&mut self, start: Span) -> PResult<Item> {
        self.expect_word("indicator")?;
        let (name, _) = self.string("the indicator name in quotes")?;
        self.expect_word("version")?;
        let version = self.count("the version number")?;
        self.expect_word("as")?;
        let (alias, _) = self.name("the name to call it by")?;
        Ok(Item::UseIndicator {
            name,
            version,
            alias,
            span: start,
        })
    }
}
