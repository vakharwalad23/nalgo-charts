//! Translates a Pine Script v5 or v6 indicator into the indicator language of nalgo-charts. It never runs
//! Pine: a lexer and parser read the indicator subset, a mapper writes the matching items, and
//! whatever has no counterpart is listed back and left as a comment where it stood.

mod ast;
mod blocks;
mod builtins;
mod calls;
mod colors;
mod cursor;
mod emit;
mod expr;
mod functions;
mod history;
mod inputs;
mod lexer;
mod model;
mod names;
mod parser;
mod plots;
mod scope;
mod security;
mod stmts;
mod ta;
mod ta_more;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_more;

use serde::Serialize;

/// The indicator text a Pine script translates to, and what could not be translated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Translation {
    /// Indicator text in the canonical layout; it always parses.
    pub text: String,
    /// Constructs left out, in source order; each also stands as a comment in `text`.
    pub dropped: Vec<Dropped>,
}

/// A Pine construct the translation left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Dropped {
    /// Line in the Pine text, from 1.
    pub line: u32,
    /// Column in the Pine text, from 1.
    pub column: u32,
    /// The construct, such as `label.new` or `while`.
    pub what: String,
    /// Why it was left out and what to do instead.
    pub message: String,
}

/// Translates a Pine Script indicator into indicator text.
pub fn translate(pine: &str) -> Translation {
    let lexed = lexer::lex(pine);
    let program = parser::parse(&lexed);
    let model = stmts::map(&program, lexed.version);
    emit::finish(model, pine)
}
