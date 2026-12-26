//! Logical lines to statements: blocks by indentation, declarations, assignments, `if`, `for`,
//! `switch`, functions, and expressions by precedence.

use super::ast::{Block, E, Ex, IfBlock, Pos, S, St, SwitchBlock};
use super::cursor::Cur;
use super::lexer::{Lexed, Line, Tok, Token};

use super::cursor::{Fail, MAX_DEPTH, PResult};

/// Parses the lines into top-level statements.
pub(super) fn parse(lexed: &Lexed) -> Vec<S> {
    let mut p = Parser {
        lines: &lexed.lines,
        at: 0,
        depth: 0,
    };
    p.block(None)
}

struct Parser<'a> {
    lines: &'a [Line],
    at: usize,
    depth: u32,
}

const TYPES: [&str; 5] = ["int", "float", "bool", "string", "color"];
const QUALIFIERS: [&str; 3] = ["series", "simple", "const"];
const OBJECT_TYPES: [&str; 9] = [
    "line", "label", "box", "table", "linefill", "polyline", "array", "matrix", "map",
];

impl Parser<'_> {
    fn block(&mut self, parent: Option<usize>) -> Vec<S> {
        if let (Some(indent), Some(line)) = (parent, self.lines.get(self.at))
            && self.depth >= MAX_DEPTH
        {
            let pos = Pos {
                line: line.line,
                col: 1,
            };
            let text = line.text.clone();
            self.skip_body(indent);
            return vec![unsupported(
                pos,
                &text,
                "nesting",
                "blocks are nested too deeply",
            )];
        }
        self.depth += 1;
        let out = self.lines_of(parent);
        self.depth -= 1;
        out
    }

    fn lines_of(&mut self, parent: Option<usize>) -> Vec<S> {
        let mut out = Vec::new();
        while let Some(line) = self.lines.get(self.at) {
            if parent.is_some_and(|p| line.indent <= p) {
                break;
            }
            out.push(self.statement());
        }
        out
    }

    // Skips the block under a line that is not read
    fn skip_body(&mut self, indent: usize) {
        while self.lines.get(self.at).is_some_and(|l| l.indent > indent) {
            self.at += 1;
        }
    }

    fn statement(&mut self) -> S {
        let lines = self.lines;
        let Some(line) = lines.get(self.at) else {
            return unsupported(Pos::default(), "", "end of text", "nothing to read");
        };
        self.at += 1;
        let pos = Pos {
            line: line.line,
            col: line.tokens.first().map_or(1, |t| t.col),
        };
        let st = match self.statement_kind(line) {
            Ok(st) => st,
            Err(f) => {
                self.skip_body(line.indent);
                St::Unsupported {
                    what: "syntax".into(),
                    message: format!("{} (column {})", f.message, f.pos.col),
                }
            }
        };
        S {
            st,
            pos,
            text: line.text.clone(),
        }
    }

    fn statement_kind(&mut self, line: &Line) -> PResult<St> {
        if let Some((l, c, ch)) = line.bad {
            return Err(Fail {
                pos: Pos { line: l, col: c },
                message: format!("unexpected character {ch:?}"),
            });
        }
        let mut cur = Cur::new(&line.tokens, line.line);
        let first = match cur.peek() {
            Some(Tok::Ident(w)) => w.clone(),
            Some(Tok::Op("[")) => return self.tuple_decl(&mut cur, line),
            _ => String::new(),
        };
        match first.as_str() {
            "if" => {
                cur.i += 1;
                return Ok(St::If(self.if_block(&mut cur, line)?));
            }
            "switch" => {
                cur.i += 1;
                return Ok(St::Switch(self.switch_block(&mut cur, line)?));
            }
            "for" => return self.for_loop(&mut cur, line),
            "while" | "method" | "type" | "import" | "export" | "break" | "continue" | "varip" => {
                self.skip_body(line.indent);
                let message = match first.as_str() {
                    "while" => {
                        "while loops have no bound the checker can prove; use a counted for loop"
                    }
                    "varip" => "varip keeps values within a bar, which indicators here do not do",
                    "break" | "continue" => "counted loops here always run every pass",
                    _ => "user types, methods and libraries are not supported",
                };
                return Ok(St::Unsupported {
                    what: first,
                    message: message.into(),
                });
            }
            _ => {}
        }
        if is_function_head(&line.tokens) {
            return self.function(&mut cur, line);
        }
        if let Some(st) = self.declaration(&mut cur, line)? {
            return Ok(st);
        }
        let e = cur.expr()?;
        cur.done()?;
        Ok(St::Expr(e))
    }

    fn declaration(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<Option<St>> {
        let start = cur.i;
        let mut var = false;
        if cur.eat_ident("var") {
            var = true;
        }
        let mut words = Vec::new();
        while let Some(Tok::Ident(w)) = cur.peek() {
            words.push(w.clone());
            cur.i += 1;
        }
        let op = match cur.peek() {
            Some(Tok::Op(op @ ("=" | ":=" | "+=" | "-=" | "*=" | "/=" | "%="))) => *op,
            Some(Tok::Op("<" | "["))
                if words.len() == 1 && OBJECT_TYPES.contains(&words[0].as_str()) =>
            {
                self.skip_body(line.indent);
                return Ok(Some(object(&words[0])));
            }
            _ => {
                cur.i = start;
                return Ok(None);
            }
        };
        let Some(target) = words.last().cloned() else {
            cur.i = start;
            return Ok(None);
        };
        let ty = words
            .iter()
            .rev()
            .skip(1)
            .find(|w| !QUALIFIERS.contains(&w.as_str()))
            .cloned();
        if let Some(t) = &ty {
            if OBJECT_TYPES.contains(&t.as_str()) {
                self.skip_body(line.indent);
                return Ok(Some(object(t)));
            }
            if !TYPES.contains(&t.as_str()) {
                cur.i = start;
                return Ok(None);
            }
        }
        cur.i += 1;
        let value = self.value(cur, line)?;
        if op == "=" {
            Ok(Some(St::Decl {
                targets: vec![target],
                var,
                ty,
                value,
            }))
        } else {
            Ok(Some(St::Assign { target, op, value }))
        }
    }

    // The value after `=`: an expression, or an `if` or `switch` block whose branches give it
    fn value(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<E> {
        let pos = cur.pos();
        if cur.eat_ident("if") {
            let block = self.if_block(cur, line)?;
            return Ok(E {
                ex: Ex::Block(Box::new(Block::If(block))),
                pos,
            });
        }
        if cur.eat_ident("switch") {
            let block = self.switch_block(cur, line)?;
            return Ok(E {
                ex: Ex::Block(Box::new(Block::Switch(block))),
                pos,
            });
        }
        let e = cur.expr()?;
        cur.done()?;
        Ok(e)
    }

    fn tuple_decl(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<St> {
        cur.expect("[")?;
        let mut targets = Vec::new();
        loop {
            targets.push(cur.ident()?);
            if !cur.eat(",") {
                break;
            }
        }
        cur.expect("]")?;
        cur.expect("=")?;
        let value = self.value(cur, line)?;
        Ok(St::Decl {
            targets,
            var: false,
            ty: None,
            value,
        })
    }

    fn if_block(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<IfBlock> {
        let condition = cur.expr()?;
        cur.done()?;
        let body = self.block(Some(line.indent));
        let mut block = IfBlock {
            branches: vec![(condition, body)],
            otherwise: None,
        };
        let lines = self.lines;
        while let Some(next) = lines.get(self.at) {
            let starts_else = next.indent == line.indent
                && matches!(next.tokens.first().map(|t| &t.tok), Some(Tok::Ident(w)) if w == "else");
            if !starts_else {
                break;
            }
            self.at += 1;
            let mut c = Cur::new(&next.tokens, next.line);
            c.i = 1;
            if c.eat_ident("if") {
                let condition = c.expr()?;
                c.done()?;
                let body = self.block(Some(next.indent));
                block.branches.push((condition, body));
            } else {
                c.done()?;
                block.otherwise = Some(self.block(Some(next.indent)));
                break;
            }
        }
        Ok(block)
    }

    fn switch_block(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<SwitchBlock> {
        let subject = if cur.at_end() {
            None
        } else {
            Some(cur.expr()?)
        };
        cur.done()?;
        let mut cases = Vec::new();
        let lines = self.lines;
        while let Some(case) = lines.get(self.at) {
            if case.indent <= line.indent {
                break;
            }
            self.at += 1;
            let mut c = Cur::new(&case.tokens, case.line);
            let value = if c.eat("=>") {
                None
            } else {
                let v = c.expr()?;
                c.expect("=>")?;
                Some(v)
            };
            let body = if c.at_end() {
                self.block(Some(case.indent))
            } else {
                let pos = c.pos();
                let e = c.expr()?;
                c.done()?;
                vec![S {
                    st: St::Expr(e),
                    pos,
                    text: case.text.clone(),
                }]
            };
            cases.push((value, body));
        }
        Ok(SwitchBlock { subject, cases })
    }

    fn for_loop(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<St> {
        cur.i += 1;
        let var = cur.ident()?;
        if cur.eat_ident("in") {
            self.skip_body(line.indent);
            return Ok(St::Unsupported {
                what: "for ... in".into(),
                message: "loops over arrays are not supported".into(),
            });
        }
        cur.expect("=")?;
        let from = cur.expr()?;
        if !cur.eat_ident("to") {
            return Err(cur.fail("expected `to`"));
        }
        let to = cur.expr()?;
        let step = if cur.eat_ident("by") {
            Some(cur.expr()?)
        } else {
            None
        };
        cur.done()?;
        let body = self.block(Some(line.indent));
        Ok(St::For {
            var,
            from,
            to,
            step,
            body,
        })
    }

    fn function(&mut self, cur: &mut Cur<'_>, line: &Line) -> PResult<St> {
        let name = cur.ident()?;
        cur.expect("(")?;
        let mut params = Vec::new();
        while !cur.eat(")") {
            let mut word = cur.ident()?;
            while let Some(Tok::Ident(w)) = cur.peek() {
                word = w.clone();
                cur.i += 1;
            }
            let default = if cur.eat("=") {
                Some(cur.expr()?)
            } else {
                None
            };
            params.push((word, default));
            if !cur.eat(",") {
                cur.expect(")")?;
                break;
            }
        }
        cur.expect("=>")?;
        let body = if cur.at_end() {
            self.block(Some(line.indent))
        } else {
            let pos = cur.pos();
            let e = cur.expr()?;
            cur.done()?;
            vec![S {
                st: St::Expr(e),
                pos,
                text: line.text.clone(),
            }]
        };
        Ok(St::Func { name, params, body })
    }
}

fn object(kind: &str) -> St {
    St::Unsupported {
        what: kind.to_owned(),
        message: format!(
            "{kind} values are not supported; drawing objects and collections have no counterpart"
        ),
    }
}

fn unsupported(pos: Pos, text: &str, what: &str, message: &str) -> S {
    S {
        st: St::Unsupported {
            what: what.into(),
            message: message.into(),
        },
        pos,
        text: text.into(),
    }
}

// `name(...) =>` with the arrow right after the closing parenthesis
fn is_function_head(toks: &[Token]) -> bool {
    if !matches!(
        (toks.first().map(|t| &t.tok), toks.get(1).map(|t| &t.tok)),
        (Some(Tok::Ident(_)), Some(Tok::Op("(")))
    ) {
        return false;
    }
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate().skip(1) {
        match t.tok {
            Tok::Op("(" | "[") => depth += 1,
            Tok::Op(")" | "]") => {
                depth -= 1;
                if depth == 0 {
                    return matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Op("=>")));
                }
            }
            _ => {}
        }
    }
    false
}
