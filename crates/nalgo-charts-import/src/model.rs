//! What the mapper builds: the indicator's sections as units of text, each tied to the Pine
//! statement it came from, so a unit that fails the check can be turned into a comment.

use super::Dropped;
use super::ast::Pos;

/// A piece of the output and where it came from.
#[derive(Clone, Debug)]
pub(super) struct Unit {
    pub pos: Pos,
    /// The Pine construct, for the dropped list.
    pub what: String,
    pub body: Body,
}

/// The text of a unit.
#[derive(Clone, Debug)]
pub(super) enum Body {
    /// One item or statement, written on one line.
    Line(String),
    /// A comment line.
    Comment(String),
    /// A statement with nested bodies: the head line, then each part's opening line and body,
    /// then `end`.
    Block {
        head: String,
        body: Vec<Unit>,
        parts: Vec<(String, Vec<Unit>)>,
    },
}

impl Unit {
    pub(super) fn line(pos: Pos, what: &str, text: String) -> Self {
        Self {
            pos,
            what: what.to_owned(),
            body: Body::Line(text),
        }
    }

    pub(super) fn comment(pos: Pos, text: String) -> Self {
        Self {
            pos,
            what: String::new(),
            body: Body::Comment(text),
        }
    }
}

/// Every section of the indicator.
#[derive(Clone, Debug, Default)]
pub(super) struct Model {
    pub title: String,
    pub overlay: bool,
    pub inputs: Vec<Unit>,
    pub series: Vec<Unit>,
    pub lets: Vec<Unit>,
    pub vars: Vec<Unit>,
    /// Statements that run at the start of each bar before the translated ones.
    pub prologue: Vec<Unit>,
    pub rule: Vec<Unit>,
    /// Statements that run at the end of each bar.
    pub epilogue: Vec<Unit>,
    pub plots: Vec<Unit>,
    pub dropped: Vec<Dropped>,
}

impl Model {
    /// Records a dropped construct.
    pub(super) fn drop(&mut self, pos: Pos, what: &str, message: &str) {
        self.dropped.push(Dropped {
            line: pos.line,
            column: pos.col,
            what: what.to_owned(),
            message: message.to_owned(),
        });
    }
}

/// The comment left where a construct was dropped.
pub(super) fn note(pos: Pos, what: &str, source: &str) -> String {
    let mut shown: String = source
        .chars()
        .filter(|c| !c.is_control())
        .take(90)
        .collect();
    if source.chars().count() > 90 {
        shown.push_str("...");
    }
    if shown.is_empty() {
        format!("not translated (pine line {}): {what}", pos.line)
    } else {
        format!("not translated (pine line {}, {what}): {shown}", pos.line)
    }
}
