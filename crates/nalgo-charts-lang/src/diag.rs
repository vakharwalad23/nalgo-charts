//! Positions in the source text and the errors and warnings that point at them.

use serde::{Deserialize, Serialize};

/// A stretch of source text: 1-based line and column of its first character, its length in
/// characters, and its byte offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// Line, from 1; 0 when the item came from a tree without text.
    pub line: u32,
    /// Column, from 1.
    pub column: u32,
    /// Length in characters, at least 1 when known.
    pub length: u32,
    /// Byte offset of the first character.
    pub offset: u32,
}

impl Span {
    /// Whether the span points into text (trees built without text carry none).
    pub const fn is_known(&self) -> bool {
        self.line > 0
    }

    /// The span from the start of `self` to the end of `other`, on the line of `self` when the
    /// two are on different lines.
    pub fn to(self, other: Span) -> Span {
        if !self.is_known() {
            return other;
        }
        if !other.is_known() || other.offset < self.offset {
            return self;
        }
        let end = other.offset + other.length;
        let length = if other.line == self.line {
            end.saturating_sub(self.offset)
        } else {
            self.length
        };
        Span {
            length: length.max(1),
            ..self
        }
    }
}

/// How serious a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// The strategy cannot run until it is fixed.
    Error,
    /// The strategy can run; the finding is worth a look.
    Warning,
}

/// One finding of the parser or the checker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable snake_case code, listed in the language catalog.
    pub code: String,
    /// Error or warning.
    pub severity: Severity,
    /// What is wrong and how to fix it.
    pub message: String,
    /// Where in the text, when the strategy came from text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// Where in the tree, such as `rules[2].body[0].size`; empty for the whole strategy.
    pub path: String,
    /// Replacements for the text at `span` that would fix the finding, best first; only some
    /// codes carry them (`unknown_instrument`: listed keys close to the one written).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<String>,
}

impl Diagnostic {
    /// An error.
    pub fn error(code: &str, message: impl Into<String>, span: Span, path: &str) -> Self {
        Self::new(Severity::Error, code, message, span, path)
    }

    /// A warning.
    pub fn warning(code: &str, message: impl Into<String>, span: Span, path: &str) -> Self {
        Self::new(Severity::Warning, code, message, span, path)
    }

    fn new(
        severity: Severity,
        code: &str,
        message: impl Into<String>,
        span: Span,
        path: &str,
    ) -> Self {
        Self {
            code: code.to_owned(),
            severity,
            message: message.into(),
            span: span.is_known().then_some(span),
            path: path.to_owned(),
            suggestions: Vec::new(),
        }
    }

    /// Whether this finding blocks a run.
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// Findings in the order they were made, errors and warnings together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostics(pub Vec<Diagnostic>);

impl Diagnostics {
    /// Records a finding.
    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(diagnostic);
    }

    /// Records an error.
    pub fn error(&mut self, code: &str, message: impl Into<String>, span: Span, path: &str) {
        self.push(Diagnostic::error(code, message, span, path));
    }

    /// Records a warning.
    pub fn warning(&mut self, code: &str, message: impl Into<String>, span: Span, path: &str) {
        self.push(Diagnostic::warning(code, message, span, path));
    }

    /// Number of errors.
    pub fn errors(&self) -> usize {
        self.0.iter().filter(|d| d.is_error()).count()
    }

    /// Whether any finding is an error.
    pub fn has_errors(&self) -> bool {
        self.0.iter().any(Diagnostic::is_error)
    }

    /// Findings sorted by position in the text, then by order found, without repeats of the
    /// same finding at the same place (a let used twice reports its own error once).
    pub fn sorted(mut self) -> Vec<Diagnostic> {
        self.0
            .sort_by_key(|d| d.span.map_or((u32::MAX, 0), |s| (s.line, s.column)));
        let mut seen = std::collections::HashSet::new();
        self.0
            .retain(|d| seen.insert((d.code.clone(), d.message.clone(), d.span.map(|s| s.offset))));
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_join_on_one_line_and_keep_the_first_line_otherwise() {
        let a = Span {
            line: 2,
            column: 3,
            length: 2,
            offset: 10,
        };
        let b = Span {
            line: 2,
            column: 8,
            length: 4,
            offset: 15,
        };
        assert_eq!(a.to(b).length, 9);
        let c = Span {
            line: 3,
            column: 1,
            length: 4,
            offset: 30,
        };
        assert_eq!(a.to(c).length, 2);
        assert_eq!(Span::default().to(b), b);
    }

    #[test]
    fn counts_and_sorts() {
        let mut d = Diagnostics::default();
        let at = |line| Span {
            line,
            column: 1,
            length: 1,
            offset: 0,
        };
        d.warning("w", "w", at(5), "");
        d.error("e", "e", at(2), "");
        assert_eq!(d.errors(), 1);
        let sorted = d.sorted();
        assert_eq!(sorted[0].code, "e");
    }
}
