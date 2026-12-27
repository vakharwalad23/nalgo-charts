//! Expressions, by precedence climbing.

use super::{PResult, Parser};
use crate::lexer::Tok;
use crate::tree::{
    BinaryOp, Duration, Expr, ExprKind, NEG_PRECEDENCE, NOT_PRECEDENCE, NamedArg, UnaryOp, Weekday,
};

fn binary_op(tok: &Tok) -> Option<BinaryOp> {
    match tok {
        Tok::Sym("+") => Some(BinaryOp::Add),
        Tok::Sym("-") => Some(BinaryOp::Sub),
        Tok::Sym("*") => Some(BinaryOp::Mul),
        Tok::Sym("/") => Some(BinaryOp::Div),
        Tok::Sym("==") => Some(BinaryOp::Eq),
        Tok::Sym("!=") => Some(BinaryOp::Ne),
        Tok::Sym("<") => Some(BinaryOp::Lt),
        Tok::Sym("<=") => Some(BinaryOp::Le),
        Tok::Sym(">") => Some(BinaryOp::Gt),
        Tok::Sym(">=") => Some(BinaryOp::Ge),
        Tok::Sym("??") => Some(BinaryOp::Coalesce),
        Tok::Word(w) if w == "and" => Some(BinaryOp::And),
        Tok::Word(w) if w == "or" => Some(BinaryOp::Or),
        #[cfg(feature = "strategy")]
        Tok::Word(w) if w == "in" => Some(BinaryOp::In),
        _ => None,
    }
}

impl Parser {
    /// A full expression.
    pub(crate) fn expr(&mut self) -> PResult<Expr> {
        self.expr_above(0)
    }

    fn expr_above(&mut self, min: u8) -> PResult<Expr> {
        self.enter()?;
        let result = self.expr_above_inner(min);
        self.leave();
        result
    }

    fn expr_above_inner(&mut self, min: u8) -> PResult<Expr> {
        let mut left = self.unary()?;
        let mut last_comparison = false;
        while let Some(op) = binary_op(&self.peek().tok) {
            let precedence = op.precedence();
            if precedence <= min {
                break;
            }
            let op_span = self.advance().span;
            if op.is_comparison() && last_comparison {
                self.diagnostics.error(
                    "chained_comparison",
                    "comparisons do not chain; write `a < b and b < c`",
                    op_span,
                    "",
                );
            }
            let right = self.expr_above(precedence)?;
            last_comparison = op.is_comparison();
            let span = left.span.to(right.span);
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let start = self.span();
        if self.eat_sym("-") {
            let operand = self.expr_above(NEG_PRECEDENCE)?;
            return Ok(Expr {
                span: start.to(operand.span),
                kind: ExprKind::Unary {
                    op: UnaryOp::Neg,
                    operand: Box::new(operand),
                },
            });
        }
        if self.eat_word("not") {
            let operand = self.expr_above(NOT_PRECEDENCE)?;
            return Ok(Expr {
                span: start.to(operand.span),
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                },
            });
        }
        let primary = self.primary()?;
        self.postfix(primary)
    }

    fn postfix(&mut self, mut expr: Expr) -> PResult<Expr> {
        loop {
            if self.eat_sym(".") {
                let (field, span) = self.word("a field name after `.`")?;
                #[cfg(feature = "strategy")]
                if self.is_sym("(") {
                    expr = self.method(expr, field)?;
                    continue;
                }
                expr = Expr {
                    span: expr.span.to(span),
                    kind: ExprKind::Field {
                        target: Box::new(expr),
                        field,
                    },
                };
            } else if self.is_sym("[") {
                self.advance();
                let offset = self.expr()?;
                let close = self.expect_sym("]")?;
                expr = Expr {
                    span: expr.span.to(close),
                    kind: ExprKind::Index {
                        target: Box::new(expr),
                        offset: Box::new(offset),
                    },
                };
            } else {
                return Ok(expr);
            }
        }
    }

    // `.plot("TITLE")` of a used indicator
    #[cfg(feature = "strategy")]
    fn method(&mut self, target: Expr, name: String) -> PResult<Expr> {
        self.expect_sym("(")?;
        let mut args = Vec::new();
        if !self.is_sym(")") {
            loop {
                args.push(self.expr()?);
                if !self.eat_sym(",") {
                    break;
                }
            }
        }
        let close = self.expect_sym(")")?;
        Ok(Expr {
            span: target.span.to(close),
            kind: ExprKind::Method {
                target: Box::new(target),
                name,
                args,
            },
        })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let token = self.peek().clone();
        let kind = match token.tok {
            Tok::Number(value) => ExprKind::Number { value },
            Tok::Percent(value) => ExprKind::Percent { value },
            Tok::Duration(value, unit) => ExprKind::Duration {
                duration: Duration { value, unit },
            },
            Tok::Time(seconds) => ExprKind::Time { seconds },
            Tok::Date(date) => ExprKind::Date { date },
            Tok::Str(value) => ExprKind::Text { value },
            Tok::Color(value) => ExprKind::Color { value },
            Tok::Sym("(") => {
                self.advance();
                let mut inner = self.expr()?;
                let close = self.expect_sym(")")?;
                inner.span = token.span.to(close);
                return Ok(inner);
            }
            Tok::Word(word) => return self.word_primary(word),
            _ => return self.fail("a value, a name or `(`"),
        };
        self.advance();
        Ok(Expr {
            kind,
            span: token.span,
        })
    }

    fn word_primary(&mut self, word: String) -> PResult<Expr> {
        let start = self.span();
        let simple = match word.as_str() {
            "true" => Some(ExprKind::Bool { value: true }),
            "false" => Some(ExprKind::Bool { value: false }),
            "na" => Some(ExprKind::Na),
            other => Weekday::ALL
                .iter()
                .find(|d| d.word() == other)
                .map(|day| ExprKind::Weekday { day: *day }),
        };
        if let Some(kind) = simple {
            self.advance();
            return Ok(Expr { kind, span: start });
        }
        if word == "if" {
            self.advance();
            let condition = self.expr()?;
            self.expect_word("then")?;
            let then = self.expr()?;
            self.expect_word("else")?;
            let otherwise = self.expr()?;
            return Ok(Expr {
                span: start.to(otherwise.span),
                kind: ExprKind::If {
                    condition: Box::new(condition),
                    then: Box::new(then),
                    otherwise: Box::new(otherwise),
                },
            });
        }
        if super::RESERVED.contains(&word.as_str()) {
            return self.fail("a value or a name");
        }
        self.advance();
        if !self.is_sym("(") {
            return Ok(Expr {
                kind: ExprKind::Name { name: word },
                span: start,
            });
        }
        self.advance();
        let mut args = Vec::new();
        let mut named: Vec<NamedArg> = Vec::new();
        if !self.is_sym(")") {
            loop {
                let is_named = matches!(self.peek_at(0), Tok::Word(_))
                    && matches!(self.peek_at(1), Tok::Sym(":"));
                if is_named {
                    let (name, _) = self.word("an argument name")?;
                    self.advance();
                    let value = self.expr()?;
                    named.push(NamedArg { name, value });
                } else {
                    let value = self.expr()?;
                    if !named.is_empty() {
                        self.diagnostics.error(
                            "positional_after_named",
                            "positional arguments come before named ones",
                            value.span,
                            "",
                        );
                    }
                    args.push(value);
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
        }
        let close = self.expect_sym(")")?;
        Ok(Expr {
            kind: ExprKind::Call {
                name: word,
                args,
                named,
            },
            span: start.to(close),
        })
    }
}
