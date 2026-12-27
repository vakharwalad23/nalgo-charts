//! Text to tree. Errors are recorded and parsing resumes at the next item or statement, so one
//! typo reports once and the rest of the text is still checked.

#[cfg(feature = "strategy")]
mod blocks;
mod chart;
mod decl;
mod expr;
#[cfg(feature = "strategy")]
mod market;
#[cfg(feature = "strategy")]
mod order;
mod stmt;

use crate::diag::{Diagnostics, Span};
use crate::lexer::{Comment, Tok, Token, lex};
use crate::tree::{Expr, Form, LANGUAGE, Script};

/// Words that cannot be names. The list is the same with and without the `strategy` feature, so a
/// text checks the same in both.
pub const RESERVED: &[&str] = &[
    "strategy",
    "description",
    "capital",
    "product",
    "input",
    "instrument",
    "future",
    "option",
    "universe",
    "series",
    "let",
    "define",
    "var",
    "schedule",
    "risk",
    "end",
    "on",
    "when",
    "if",
    "then",
    "elif",
    "else",
    "for",
    "in",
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
    "and",
    "or",
    "not",
    "true",
    "false",
    "na",
    "all",
    "any",
    "mon",
    "tue",
    "wed",
    "thu",
    "fri",
    "sat",
    "sun",
    "as",
    "group",
    "all_or_none",
    "validity",
    "after",
    "cancel_after",
    "stop_loss",
    "target",
    "trail",
    "exit_at",
    "on_close",
    "tag",
    "lots",
    "units",
    "value",
    "market",
    "limit",
    "stop",
    "points",
    "at",
    "follow",
];

/// Words that start a top-level item.
const ITEM_STARTS: &[&str] = &[
    "description",
    "input",
    "series",
    "let",
    "define",
    "var",
    "on",
    "overlay",
    "pane",
    "plot",
    "hline",
    "fill",
    "marker",
    "background",
];

/// Words that start an item only a strategy has.
#[cfg(feature = "strategy")]
const STRATEGY_ITEM_STARTS: &[&str] = &[
    "capital",
    "product",
    "instrument",
    "future",
    "option",
    "universe",
    "schedule",
    "risk",
    "use",
];

fn starts_item(word: &str) -> bool {
    #[cfg(feature = "strategy")]
    if STRATEGY_ITEM_STARTS.contains(&word) {
        return true;
    }
    ITEM_STARTS.contains(&word)
}

/// Deepest nesting of expressions and blocks the parser follows.
const MAX_DEPTH: u32 = 32;

/// Result of parsing a text: the tree when the text could be read at all, and every finding.
#[derive(Clone, Debug)]
pub struct Parsed {
    /// The tree; `None` when the first line is missing or unreadable.
    pub tree: Option<Script>,
    /// Errors found while reading.
    pub diagnostics: Diagnostics,
}

/// Reads a script.
pub fn parse(text: &str) -> Parsed {
    let mut diagnostics = Diagnostics::default();
    let lexed = lex(text, &mut diagnostics);
    let mut parser = Parser {
        tokens: lexed.tokens,
        comments: lexed.comments,
        pos: 0,
        next_comment: 0,
        diagnostics,
        depth: 0,
    };
    let tree = parser.script();
    Parsed {
        tree,
        diagnostics: parser.diagnostics,
    }
}

/// Reads one expression, such as the value a run gives an input.
pub fn parse_expr(text: &str) -> Result<Expr, Diagnostics> {
    let mut diagnostics = Diagnostics::default();
    let lexed = lex(text, &mut diagnostics);
    let mut parser = Parser {
        tokens: lexed.tokens,
        comments: lexed.comments,
        pos: 0,
        next_comment: 0,
        diagnostics,
        depth: 0,
    };
    let parsed = parser.expr();
    if parsed.is_ok() && !parser.at_end() {
        let span = parser.span();
        let found = Parser::describe(&parser.peek().tok);
        parser.diagnostics.error(
            "unexpected_token",
            format!("expected the end of the expression, found {found}"),
            span,
            "",
        );
    }
    match parsed {
        Ok(expr) if !parser.diagnostics.has_errors() => Ok(expr),
        _ => Err(parser.diagnostics),
    }
}

/// Raised to unwind to the nearest recovery point; the error is already recorded.
#[derive(Debug)]
pub(crate) struct Bail;

pub(crate) type PResult<T> = Result<T, Bail>;

pub(crate) struct Parser {
    tokens: Vec<Token>,
    comments: Vec<Comment>,
    pos: usize,
    next_comment: usize,
    pub(crate) diagnostics: Diagnostics,
    depth: u32,
}

impl Parser {
    pub(crate) fn peek(&self) -> &Token {
        let last = self.tokens.len().saturating_sub(1);
        &self.tokens[self.pos.min(last)]
    }

    pub(crate) fn peek_at(&self, ahead: usize) -> &Tok {
        let last = self.tokens.len().saturating_sub(1);
        &self.tokens[(self.pos + ahead).min(last)].tok
    }

    pub(crate) fn span(&self) -> Span {
        self.peek().span
    }

    #[cfg(feature = "strategy")]
    pub(crate) fn prev_span(&self) -> Span {
        self.tokens
            .get(self.pos.saturating_sub(1))
            .map_or_else(Span::default, |t| t.span)
    }

    pub(crate) fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    pub(crate) fn at_end(&self) -> bool {
        matches!(self.peek().tok, Tok::End)
    }

    pub(crate) fn is_word(&self, word: &str) -> bool {
        matches!(&self.peek().tok, Tok::Word(w) if w == word)
    }

    #[cfg(feature = "strategy")]
    pub(crate) fn is_word_at(&self, ahead: usize, word: &str) -> bool {
        matches!(self.peek_at(ahead), Tok::Word(w) if w == word)
    }

    pub(crate) fn is_sym(&self, sym: &str) -> bool {
        matches!(&self.peek().tok, Tok::Sym(s) if *s == sym)
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        if self.is_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_sym(&mut self, sym: &str) -> bool {
        if self.is_sym(sym) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub(crate) fn describe(tok: &Tok) -> String {
        match tok {
            Tok::Word(w) => format!("`{w}`"),
            Tok::Number(n) => format!("number {n}"),
            Tok::Percent(n) => format!("{n}%"),
            Tok::Duration(n, unit) => format!("duration {n}{}", unit.suffix()),
            Tok::BarLength(tf) => format!("bar length {}", crate::printer::timeframe_text(*tf)),
            Tok::Time(_) => "a time".to_owned(),
            Tok::Date(d) => format!("date {d}"),
            Tok::Str(_) => "a string".to_owned(),
            Tok::Color(c) => format!("color {c}"),
            Tok::Sym(s) => format!("`{s}`"),
            Tok::End => "the end of the text".to_owned(),
        }
    }

    pub(crate) fn fail<T>(&mut self, expected: &str) -> PResult<T> {
        let token = self.peek().clone();
        let found = Self::describe(&token.tok);
        let (code, message) = if matches!(token.tok, Tok::End) {
            (
                "unexpected_end",
                format!("expected {expected}, but the text ends; is an `end` missing?"),
            )
        } else {
            (
                "unexpected_token",
                format!("expected {expected}, found {found}"),
            )
        };
        self.diagnostics.error(code, message, token.span, "");
        Err(Bail)
    }

    pub(crate) fn expect_word(&mut self, word: &str) -> PResult<Span> {
        if self.is_word(word) {
            Ok(self.advance().span)
        } else {
            self.fail(&format!("`{word}`"))
        }
    }

    pub(crate) fn expect_sym(&mut self, sym: &str) -> PResult<Span> {
        if self.is_sym(sym) {
            Ok(self.advance().span)
        } else {
            self.fail(&format!("`{sym}`"))
        }
    }

    /// Any word, as written.
    pub(crate) fn word(&mut self, what: &str) -> PResult<(String, Span)> {
        if let Tok::Word(w) = &self.peek().tok {
            let w = w.clone();
            let span = self.advance().span;
            return Ok((w, span));
        }
        self.fail(what)
    }

    /// A word the user chooses as a name: not reserved.
    pub(crate) fn name(&mut self, what: &str) -> PResult<(String, Span)> {
        let (word, span) = self.word(what)?;
        if RESERVED.contains(&word.as_str()) {
            self.diagnostics.error(
                "reserved_word",
                format!("`{word}` is a keyword and cannot be used as a name"),
                span,
                "",
            );
        }
        Ok((word, span))
    }

    pub(crate) fn string(&mut self, what: &str) -> PResult<(String, Span)> {
        if let Tok::Str(s) = &self.peek().tok {
            let s = s.clone();
            let span = self.advance().span;
            return Ok((s, span));
        }
        self.fail(what)
    }

    /// A whole number literal from 0.
    pub(crate) fn count(&mut self, what: &str) -> PResult<u32> {
        if let Tok::Number(n) = self.peek().tok
            && n >= 0.0
            && n.fract() == 0.0
            && n <= f64::from(u32::MAX)
        {
            self.advance();
            return Ok(n as u32);
        }
        self.fail(what)
    }

    pub(crate) fn enter(&mut self) -> PResult<()> {
        if self.depth >= MAX_DEPTH {
            let span = self.span();
            self.diagnostics.error(
                "too_deep",
                format!("nesting deeper than {MAX_DEPTH} levels"),
                span,
                "",
            );
            return Err(Bail);
        }
        self.depth += 1;
        Ok(())
    }

    pub(crate) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Comments that start before the next token, in order.
    pub(crate) fn take_comments(&mut self) -> Vec<String> {
        let offset = self.span().offset;
        let mut out = Vec::new();
        while let Some(comment) = self.comments.get(self.next_comment) {
            if comment.span.offset >= offset {
                break;
            }
            out.push(comment.text.clone());
            self.next_comment += 1;
        }
        out
    }

    /// Skips to the next token at the start of a line that starts a top-level item.
    pub(crate) fn recover_item(&mut self) {
        loop {
            let token = self.peek();
            if matches!(token.tok, Tok::End) {
                return;
            }
            if token.span.column == 1 && matches!(&token.tok, Tok::Word(w) if starts_item(w)) {
                return;
            }
            self.advance();
        }
    }

    fn form(&mut self) -> PResult<Form> {
        if self.eat_word("indicator") {
            return Ok(Form::Indicator);
        }
        #[cfg(feature = "strategy")]
        if self.eat_word("strategy") {
            return Ok(Form::Strategy);
        }
        self.fail("`indicator` on the first line")
    }

    fn script(&mut self) -> Option<Script> {
        let comments = self.take_comments();
        let start = self.span();
        let form = self.form().ok()?;
        let what = format!("the {} name in quotes", form.word());
        let name = match self.string(&what) {
            Ok((name, _)) => name,
            Err(Bail) => return None,
        };
        let mut items: Vec<crate::tree::Item> = comments
            .into_iter()
            .map(|text| crate::tree::Item::Comment { text })
            .collect();
        while !self.at_end() {
            for text in self.take_comments() {
                items.push(crate::tree::Item::Comment { text });
            }
            if self.at_end() {
                break;
            }
            match self.item() {
                Ok(item) => items.push(item),
                Err(Bail) => self.recover_item(),
            }
        }
        for text in self.take_rest_of_comments() {
            items.push(crate::tree::Item::Comment { text });
        }
        Some(Script {
            language: LANGUAGE.to_owned(),
            form,
            name,
            items,
            span: start,
        })
    }

    fn take_rest_of_comments(&mut self) -> Vec<String> {
        let rest = self
            .comments
            .get(self.next_comment..)
            .unwrap_or_default()
            .iter()
            .map(|c| c.text.clone())
            .collect();
        self.next_comment = self.comments.len();
        rest
    }
}

#[cfg(feature = "strategy")]
#[cfg(test)]
mod strategy_tests;
#[cfg(test)]
mod tests;
