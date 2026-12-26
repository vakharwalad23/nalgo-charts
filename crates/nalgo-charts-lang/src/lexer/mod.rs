//! Turns source text into tokens and comments. Newlines carry no meaning; every statement starts
//! with a keyword.

use crate::diag::{Diagnostics, Span};
use crate::tree::Timeframe;

/// What a token is.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// A word: identifier or keyword (the parser tells them apart).
    Word(String),
    /// A number as written and its value.
    Number(f64),
    /// A number followed directly by `%`; the value is the number as written (2 for `2%`).
    Percent(f64),
    /// A number followed directly by a unit: `5m`, `2h`, `1mo`.
    Duration(u32, DurationUnit),
    /// A bar length that is no duration: `250ms`, `100t`, `1y`.
    BarLength(Timeframe),
    /// A time of day `HH:MM` or `HH:MM:SS`, in seconds after midnight.
    Time(u32),
    /// A date `YYYY-MM-DD`.
    Date(String),
    /// A string literal with escapes resolved.
    Str(String),
    /// A color `#rrggbb`, lowercase.
    Color(String),
    /// Punctuation or an operator.
    Sym(&'static str),
    /// End of input.
    End,
}

/// Unit of a duration literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DurationUnit {
    /// Seconds.
    #[serde(rename = "s")]
    Seconds,
    /// Minutes.
    #[serde(rename = "m")]
    Minutes,
    /// Hours.
    #[serde(rename = "h")]
    Hours,
    /// Trading days for timeframes, calendar days for waits.
    #[serde(rename = "d")]
    Days,
    /// Weeks.
    #[serde(rename = "w")]
    Weeks,
    /// Months.
    #[serde(rename = "mo")]
    Months,
}

impl DurationUnit {
    /// Suffix as written.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Seconds => "s",
            Self::Minutes => "m",
            Self::Hours => "h",
            Self::Days => "d",
            Self::Weeks => "w",
            Self::Months => "mo",
        }
    }

    /// Seconds in one unit; a month counts 30 days when used as a wait.
    pub const fn seconds(self) -> i64 {
        match self {
            Self::Seconds => 1,
            Self::Minutes => 60,
            Self::Hours => 3_600,
            Self::Days => 86_400,
            Self::Weeks => 7 * 86_400,
            Self::Months => 30 * 86_400,
        }
    }
}

/// A token and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// What it is.
    pub tok: Tok,
    /// Where it is.
    pub span: Span,
}

/// A `#` comment and where it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Text after `#`, trimmed.
    pub text: String,
    /// Where the `#` is.
    pub span: Span,
}

/// Tokens and comments of a source text.
#[derive(Clone, Debug, Default)]
pub struct Lexed {
    /// Tokens, ending with `End`.
    pub tokens: Vec<Token>,
    /// Comments in text order.
    pub comments: Vec<Comment>,
}

const SYMBOLS: [&str; 22] = [
    "==", "!=", "<=", ">=", "??", "..", "(", ")", "[", "]", ",", ".", ":", "+", "-", "*", "/", "=",
    "<", ">", "{", "}",
];

struct Cursor<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: u32,
    line_start: usize,
}

impl Cursor<'_> {
    fn peek(&self, ahead: usize) -> u8 {
        self.bytes.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn span_from(&self, start: usize, line: u32, line_start: usize) -> Span {
        let chars = self
            .text
            .get(start..self.pos)
            .map_or(1, |s| s.chars().count());
        let column = self
            .text
            .get(line_start..start)
            .map_or(1, |s| s.chars().count() + 1);
        Span {
            line,
            column: u32::try_from(column).unwrap_or(u32::MAX),
            length: u32::try_from(chars.max(1)).unwrap_or(u32::MAX),
            offset: u32::try_from(start).unwrap_or(u32::MAX),
        }
    }

    fn advance_char(&mut self) {
        let width = self
            .text
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
            .map_or(1, char::len_utf8);
        if self.peek(0) == b'\n' {
            self.line += 1;
            self.line_start = self.pos + 1;
        }
        self.pos += width;
    }
}

fn digits_at(bytes: &[u8], at: usize, count: usize) -> bool {
    (0..count).all(|i| bytes.get(at + i).is_some_and(u8::is_ascii_digit))
}

fn two_digits(bytes: &[u8], at: usize) -> Option<u32> {
    let a = bytes.get(at)?;
    let b = bytes.get(at + 1)?;
    Some(u32::from(a - b'0') * 10 + u32::from(b - b'0'))
}

/// Splits `text` into tokens and comments; unreadable characters become errors and are skipped.
pub fn lex(text: &str, diagnostics: &mut Diagnostics) -> Lexed {
    let mut cur = Cursor {
        text,
        bytes: text.as_bytes(),
        pos: 0,
        line: 1,
        line_start: 0,
    };
    let mut out = Lexed::default();
    while cur.pos < cur.bytes.len() {
        let c = cur.peek(0);
        let (start, line, line_start) = (cur.pos, cur.line, cur.line_start);
        if c.is_ascii_whitespace() {
            cur.advance_char();
            continue;
        }
        if c == b'#'
            && let Some(color) = color_at(&cur, out.tokens.last())
        {
            cur.pos += 7;
            let span = cur.span_from(start, line, line_start);
            out.tokens.push(Token {
                tok: Tok::Color(color),
                span,
            });
            continue;
        }
        if c == b'#' {
            while cur.pos < cur.bytes.len() && cur.peek(0) != b'\n' {
                cur.advance_char();
            }
            let raw = text.get(start + 1..cur.pos).unwrap_or("");
            out.comments.push(Comment {
                text: raw.trim().to_owned(),
                span: cur.span_from(start, line, line_start),
            });
            continue;
        }
        let tok = if c.is_ascii_digit() {
            number(&mut cur, diagnostics)
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while cur.peek(0).is_ascii_alphanumeric() || cur.peek(0) == b'_' {
                cur.pos += 1;
            }
            Some(Tok::Word(text.get(start..cur.pos).unwrap_or("").to_owned()))
        } else if c == b'"' {
            string(&mut cur, diagnostics)
        } else if let Some(sym) = SYMBOLS.iter().find(|s| {
            text.get(cur.pos..)
                .is_some_and(|rest| rest.starts_with(**s))
        }) {
            cur.pos += sym.len();
            Some(Tok::Sym(sym))
        } else {
            cur.advance_char();
            let span = cur.span_from(start, line, line_start);
            let shown = text.get(start..cur.pos).unwrap_or("?");
            diagnostics.error(
                "unexpected_character",
                format!("unexpected character {shown:?}"),
                span,
                "",
            );
            None
        };
        if let Some(tok) = tok {
            let span = cur.span_from(start, line, line_start);
            out.tokens.push(Token { tok, span });
        }
    }
    let end = Span {
        line: cur.line,
        column: u32::try_from(cur.pos - cur.line_start + 1).unwrap_or(u32::MAX),
        length: 1,
        offset: u32::try_from(cur.pos).unwrap_or(u32::MAX),
    };
    out.tokens.push(Token {
        tok: Tok::End,
        span: end,
    });
    out
}

/// Words and symbols after which `#rrggbb` on the same line is a color rather than a comment.
const COLOR_AFTER: &[&str] = &["color", "then", "else", "=", "(", ",", "??", ":"];

// A color is `#` and six hex digits not followed by a word character, written where a value
// follows one of COLOR_AFTER on the same line; anywhere else `#` starts a comment as it always did
fn color_at(cur: &Cursor<'_>, previous: Option<&Token>) -> Option<String> {
    let previous = previous?;
    if previous.span.line != cur.line {
        return None;
    }
    let after = match &previous.tok {
        Tok::Word(w) => COLOR_AFTER.contains(&w.as_str()),
        Tok::Sym(s) => COLOR_AFTER.contains(s),
        _ => false,
    };
    let hex = (1..=6).all(|i| cur.peek(i).is_ascii_hexdigit());
    let ends = !(cur.peek(7).is_ascii_alphanumeric() || cur.peek(7) == b'_');
    if !(after && hex && ends) {
        return None;
    }
    cur.text
        .get(cur.pos..cur.pos + 7)
        .map(str::to_ascii_lowercase)
}

fn number(cur: &mut Cursor<'_>, diagnostics: &mut Diagnostics) -> Option<Tok> {
    let (start, line, line_start) = (cur.pos, cur.line, cur.line_start);
    let bytes = cur.bytes;
    // A date is exactly YYYY-MM-DD
    if digits_at(bytes, start, 4)
        && bytes.get(start + 4) == Some(&b'-')
        && digits_at(bytes, start + 5, 2)
        && bytes.get(start + 7) == Some(&b'-')
        && digits_at(bytes, start + 8, 2)
        && !bytes.get(start + 10).is_some_and(u8::is_ascii_alphanumeric)
    {
        cur.pos += 10;
        return Some(Tok::Date(
            cur.text.get(start..cur.pos).unwrap_or("").to_owned(),
        ));
    }
    // A time is HH:MM or HH:MM:SS
    if digits_at(bytes, start, 2)
        && bytes.get(start + 2) == Some(&b':')
        && digits_at(bytes, start + 3, 2)
    {
        let hours = two_digits(bytes, start)?;
        let minutes = two_digits(bytes, start + 3)?;
        cur.pos += 5;
        let mut seconds = 0;
        if bytes.get(cur.pos) == Some(&b':') && digits_at(bytes, cur.pos + 1, 2) {
            seconds = two_digits(bytes, cur.pos + 1)?;
            cur.pos += 3;
        }
        if hours > 23 || minutes > 59 || seconds > 59 {
            diagnostics.error(
                "invalid_time",
                "a time of day runs from 00:00 to 23:59:59",
                cur.span_from(start, line, line_start),
                "",
            );
        }
        return Some(Tok::Time(hours * 3_600 + minutes * 60 + seconds));
    }
    while cur.peek(0).is_ascii_digit() || (cur.peek(0) == b'_' && cur.peek(1).is_ascii_digit()) {
        cur.pos += 1;
    }
    if cur.peek(0) == b'.' && cur.peek(1).is_ascii_digit() {
        cur.pos += 1;
        while cur.peek(0).is_ascii_digit() {
            cur.pos += 1;
        }
    }
    let written: String = cur
        .text
        .get(start..cur.pos)
        .unwrap_or("0")
        .chars()
        .filter(|c| *c != '_')
        .collect();
    let value: f64 = written.parse().unwrap_or(0.0);
    if cur.peek(0) == b'%' {
        cur.pos += 1;
        return Some(Tok::Percent(value));
    }
    let ends = |width: usize| !(cur.peek(width).is_ascii_alphanumeric() || cur.peek(width) == b'_');
    if let Ok(n) = written.parse() {
        let bars = match (cur.peek(0), cur.peek(1)) {
            (b'm', b's') => Some((Timeframe::Millis { n }, 2)),
            (b't', _) => Some((Timeframe::Ticks { n }, 1)),
            (b'y', _) => Some((Timeframe::Years { n }, 1)),
            _ => None,
        };
        if let Some((timeframe, width)) = bars.filter(|(_, width)| ends(*width)) {
            cur.pos += width;
            return Some(Tok::BarLength(timeframe));
        }
    }
    let unit = if cur.peek(0) == b'm' && cur.peek(1) == b'o' {
        Some((DurationUnit::Months, 2))
    } else {
        match cur.peek(0) {
            b's' => Some((DurationUnit::Seconds, 1)),
            b'm' => Some((DurationUnit::Minutes, 1)),
            b'h' => Some((DurationUnit::Hours, 1)),
            b'd' => Some((DurationUnit::Days, 1)),
            b'w' => Some((DurationUnit::Weeks, 1)),
            _ => None,
        }
    };
    if let Some((unit, width)) = unit
        && ends(width)
    {
        cur.pos += width;
        let whole = written.contains('.').then_some(()).is_none();
        let count = u32::try_from(value as i64).ok().filter(|_| whole);
        return match count {
            Some(count) => Some(Tok::Duration(count, unit)),
            None => {
                diagnostics.error(
                    "invalid_duration",
                    "a duration is a whole number with a unit, such as 5m or 2h",
                    cur.span_from(start, line, line_start),
                    "",
                );
                None
            }
        };
    }
    if cur.peek(0).is_ascii_alphabetic() || cur.peek(0) == b'_' {
        while cur.peek(0).is_ascii_alphanumeric() || cur.peek(0) == b'_' {
            cur.pos += 1;
        }
        diagnostics.error(
            "invalid_number",
            "a number cannot run into a word; leave a space, or use a unit s, m, h, d, w or mo",
            cur.span_from(start, line, line_start),
            "",
        );
        return None;
    }
    Some(Tok::Number(value))
}

fn string(cur: &mut Cursor<'_>, diagnostics: &mut Diagnostics) -> Option<Tok> {
    let (start, line, line_start) = (cur.pos, cur.line, cur.line_start);
    cur.pos += 1;
    let mut value = String::new();
    loop {
        if cur.pos >= cur.bytes.len() || cur.peek(0) == b'\n' {
            diagnostics.error(
                "unclosed_string",
                "a string needs its closing quote on the same line",
                cur.span_from(start, line, line_start),
                "",
            );
            return None;
        }
        let c = cur.peek(0);
        if c == b'"' {
            cur.pos += 1;
            return Some(Tok::Str(value));
        }
        if c == b'\\' {
            let escaped = match cur.peek(1) {
                b'"' => Some('"'),
                b'\\' => Some('\\'),
                b'n' => Some('\n'),
                _ => None,
            };
            if let Some(ch) = escaped {
                value.push(ch);
                cur.pos += 2;
                continue;
            }
            diagnostics.error(
                "invalid_escape",
                "inside a string, write \\\" for a quote, \\\\ for a backslash and \\n for a new line",
                cur.span_from(cur.pos, line, line_start),
                "",
            );
            cur.pos += 1;
            continue;
        }
        let rest = cur.text.get(cur.pos..).unwrap_or("");
        let ch = rest.chars().next().unwrap_or('?');
        value.push(ch);
        cur.pos += ch.len_utf8();
    }
}

#[cfg(test)]
mod tests;
