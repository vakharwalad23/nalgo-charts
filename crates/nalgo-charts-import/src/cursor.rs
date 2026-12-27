//! A cursor over the tokens of one logical line, and expressions by precedence.

use super::ast::{Arg, E, Ex, Pos};
use super::lexer::{Tok, Token};

/// Why a line could not be read.
#[derive(Clone, Debug)]
pub(super) struct Fail {
    pub pos: Pos,
    pub message: String,
}

pub(super) type PResult<T> = Result<T, Fail>;

/// A cursor over the tokens of one logical line.
pub(super) struct Cur<'a> {
    pub toks: &'a [Token],
    pub i: usize,
    pub end: Pos,
    depth: u32,
}

/// Deepest nesting of expressions read, so a hostile line cannot overflow the stack.
pub(super) const MAX_DEPTH: u32 = 32;

impl<'a> Cur<'a> {
    pub(super) fn new(toks: &'a [Token], line: u32) -> Self {
        let end = toks.last().map_or(Pos { line, col: 1 }, |t| Pos {
            line: t.line,
            col: t.col + 1,
        });
        Self {
            toks,
            i: 0,
            end,
            depth: 0,
        }
    }

    pub(super) fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.tok)
    }

    pub(super) fn pos(&self) -> Pos {
        self.toks.get(self.i).map_or(self.end, |t| Pos {
            line: t.line,
            col: t.col,
        })
    }

    pub(super) fn at_end(&self) -> bool {
        self.i >= self.toks.len()
    }

    pub(super) fn fail(&self, message: &str) -> Fail {
        Fail {
            pos: self.pos(),
            message: message.into(),
        }
    }

    pub(super) fn eat(&mut self, op: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(o)) if *o == op) {
            self.i += 1;
            return true;
        }
        false
    }

    pub(super) fn eat_ident(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Ident(w)) if w == word) {
            self.i += 1;
            return true;
        }
        false
    }

    pub(super) fn expect(&mut self, op: &str) -> PResult<()> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(self.fail(&format!("expected `{op}`")))
        }
    }

    pub(super) fn ident(&mut self) -> PResult<String> {
        match self.peek() {
            Some(Tok::Ident(w)) => {
                let w = w.clone();
                self.i += 1;
                Ok(w)
            }
            _ => Err(self.fail("expected a name")),
        }
    }

    pub(super) fn done(&self) -> PResult<()> {
        if self.at_end() {
            Ok(())
        } else {
            Err(self.fail("unexpected text after the statement"))
        }
    }
}

const BINARY: [(&str, u8); 13] = [
    ("or", 1),
    ("and", 2),
    ("==", 3),
    ("!=", 3),
    ("<", 4),
    ("<=", 4),
    (">", 4),
    (">=", 4),
    ("+", 5),
    ("-", 5),
    ("*", 6),
    ("/", 6),
    ("%", 6),
];

impl Cur<'_> {
    /// An expression: a ternary over binary operators.
    pub(super) fn expr(&mut self) -> PResult<E> {
        self.nested(Self::ternary)
    }

    // Runs `read` one level deeper, refusing past the limit
    fn nested(&mut self, read: fn(&mut Self) -> PResult<E>) -> PResult<E> {
        if self.depth >= MAX_DEPTH {
            return Err(self.fail("the expression is nested too deeply"));
        }
        self.depth += 1;
        let out = read(self);
        self.depth -= 1;
        out
    }

    fn ternary(&mut self) -> PResult<E> {
        let pos = self.pos();
        let condition = self.binary(1)?;
        if !self.eat("?") {
            return Ok(condition);
        }
        let then = self.expr()?;
        self.expect(":")?;
        let otherwise = self.expr()?;
        Ok(E {
            ex: Ex::Ternary(Box::new(condition), Box::new(then), Box::new(otherwise)),
            pos,
        })
    }

    fn binary_op(&self) -> Option<(&'static str, u8)> {
        let word = match self.peek()? {
            Tok::Op(op) => *op,
            Tok::Ident(w) if w == "and" => "and",
            Tok::Ident(w) if w == "or" => "or",
            _ => return None,
        };
        BINARY.iter().find(|(o, _)| *o == word).copied()
    }

    fn binary(&mut self, min: u8) -> PResult<E> {
        let mut left = self.unary()?;
        while let Some((op, prec)) = self.binary_op() {
            if prec < min {
                break;
            }
            let pos = left.pos;
            self.i += 1;
            let right = self.binary(prec + 1)?;
            left = E {
                ex: Ex::Binary(op, Box::new(left), Box::new(right)),
                pos,
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> PResult<E> {
        let pos = self.pos();
        let op = if self.eat("-") {
            "-"
        } else if self.eat("+") {
            "+"
        } else if self.eat_ident("not") {
            "not"
        } else {
            return self.postfix();
        };
        let operand = self.nested(Self::unary)?;
        Ok(E {
            ex: Ex::Unary(op, Box::new(operand)),
            pos,
        })
    }

    fn postfix(&mut self) -> PResult<E> {
        let mut e = self.primary()?;
        loop {
            if self.eat("[") {
                let offset = self.expr()?;
                self.expect("]")?;
                let pos = e.pos;
                e = E {
                    ex: Ex::Index(Box::new(e), Box::new(offset)),
                    pos,
                };
            } else if matches!(self.peek(), Some(Tok::Op("("))) {
                let Ex::Name(name) = &e.ex else {
                    return Err(self.fail("only names can be called"));
                };
                let name = name.clone();
                self.i += 1;
                let args = self.args()?;
                e = E {
                    ex: Ex::Call(name, args),
                    pos: e.pos,
                };
            } else if self.eat(".") {
                return Err(self.fail("methods and fields of values are not supported"));
            } else {
                return Ok(e);
            }
        }
    }

    fn args(&mut self) -> PResult<Vec<Arg>> {
        let mut args = Vec::new();
        if self.eat(")") {
            return Ok(args);
        }
        loop {
            let named = matches!(
                (self.peek(), self.toks.get(self.i + 1).map(|t| &t.tok)),
                (Some(Tok::Ident(_)), Some(Tok::Op("=")))
            );
            let name = if named {
                let n = self.ident()?;
                self.i += 1;
                Some(n)
            } else {
                None
            };
            let value = self.expr()?;
            args.push(Arg { name, value });
            if self.eat(")") {
                return Ok(args);
            }
            self.expect(",")?;
        }
    }

    fn primary(&mut self) -> PResult<E> {
        let pos = self.pos();
        let Some(tok) = self.peek().cloned() else {
            return Err(self.fail("expected a value"));
        };
        self.i += 1;
        let ex = match tok {
            Tok::Num(n) => Ex::Num(n),
            Tok::Str(s) => Ex::Str(s),
            Tok::Color(c) => Ex::Color(c),
            Tok::Ident(w) => match w.as_str() {
                "true" => Ex::Bool(true),
                "false" => Ex::Bool(false),
                "na" if !matches!(self.peek(), Some(Tok::Op("("))) => Ex::Na,
                "if" | "switch" => {
                    return Err(Fail {
                        pos,
                        message: format!("`{w}` blocks are read only as a whole value after `=`"),
                    });
                }
                _ => Ex::Name(w),
            },
            Tok::Op("(") => {
                let inner = self.expr()?;
                self.expect(")")?;
                return Ok(inner);
            }
            Tok::Op("[") => {
                let mut items = Vec::new();
                loop {
                    items.push(self.expr()?);
                    if self.eat("]") {
                        break;
                    }
                    self.expect(",")?;
                }
                Ex::Tuple(items)
            }
            Tok::Op(op) => {
                return Err(Fail {
                    pos,
                    message: format!("unexpected `{op}`"),
                });
            }
        };
        Ok(E { ex, pos })
    }
}
