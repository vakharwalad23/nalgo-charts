//! Pine text to logical lines of tokens: comments stripped, continuation lines joined, and the
//! indentation of each line kept, since Pine blocks are made by indentation.

/// What a token is.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tok {
    /// A name, with namespaces joined by dots (`ta.sma`, `color.red`).
    Ident(String),
    /// A number.
    Num(f64),
    /// A string literal with escapes resolved.
    Str(String),
    /// A color literal `#rrggbb` or `#rrggbbaa`, lowercase.
    Color(String),
    /// An operator or punctuation.
    Op(&'static str),
}

/// A token and where it starts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Token {
    pub tok: Tok,
    pub line: u32,
    pub col: u32,
}

/// One logical line: the tokens of a statement head or a whole statement.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    /// Indentation in columns, a tab counting four.
    pub indent: usize,
    pub tokens: Vec<Token>,
    /// Line of the first token.
    pub line: u32,
    /// The source of the first physical line, trimmed, for comments.
    pub text: String,
    /// A character no Pine token starts with, and where.
    pub bad: Option<(u32, u32, char)>,
}

/// The lines of a Pine text and its `//@version`.
#[derive(Clone, Debug, Default)]
pub(super) struct Lexed {
    pub lines: Vec<Line>,
    pub version: Option<u32>,
}

const OPS: [&str; 27] = [
    ":=", "+=", "-=", "*=", "/=", "%=", "==", "!=", "<=", ">=", "=>", "+", "-", "*", "/", "%", "<",
    ">", "=", "?", ":", ",", "(", ")", "[", "]", ".",
];

// Operators after which a statement goes on to the next line
const CONTINUES: [&str; 17] = [
    "+", "-", "*", "/", "%", "<", ">", "<=", ">=", "==", "!=", "?", ":", ",", "(", "[", "=",
];

/// Splits Pine text into logical lines.
pub(super) fn lex(text: &str) -> Lexed {
    let mut out = Lexed::default();
    let mut depth: i32 = 0;
    for (index, raw) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let trimmed = raw.trim();
        if let Some(rest) = trimmed.strip_prefix("//@version=") {
            out.version = rest.trim().parse().ok();
            continue;
        }
        let indent = indentation(raw);
        let (tokens, bad) = tokens(raw, number);
        if tokens.is_empty() && bad.is_none() {
            continue;
        }
        let joins = out.lines.last().is_some_and(|last| {
            depth > 0
                || (!indent.is_multiple_of(4) && indent > last.indent)
                || last
                    .tokens
                    .last()
                    .is_some_and(|t| matches!(t.tok, Tok::Op(op) if CONTINUES.contains(&op)))
        });
        for t in &tokens {
            match t.tok {
                Tok::Op("(" | "[") => depth += 1,
                Tok::Op(")" | "]") => depth = (depth - 1).max(0),
                _ => {}
            }
        }
        match out.lines.last_mut() {
            Some(last) if joins => {
                last.tokens.extend(tokens);
                if last.bad.is_none() {
                    last.bad = bad;
                }
            }
            _ => out.lines.push(Line {
                indent,
                tokens,
                line: number,
                text: trimmed.to_owned(),
                bad,
            }),
        }
    }
    out
}

fn indentation(raw: &str) -> usize {
    let mut n = 0;
    for c in raw.chars() {
        match c {
            ' ' => n += 1,
            '\t' => n += 4,
            _ => break,
        }
    }
    n
}

type Lexed1 = (Vec<Token>, Option<(u32, u32, char)>);

fn tokens(raw: &str, line: u32) -> Lexed1 {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut bad = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let col = u32::try_from(i + 1).unwrap_or(u32::MAX);
        let at = |tok| Token { tok, line, col };
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let (value, next) = number(&chars, i);
            out.push(at(Tok::Num(value)));
            i = next;
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() {
                let d = chars[i];
                let dotted = d == '.'
                    && chars
                        .get(i + 1)
                        .is_some_and(|n| n.is_ascii_alphabetic() || *n == '_');
                if d.is_ascii_alphanumeric() || d == '_' || dotted {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(at(Tok::Ident(chars[start..i].iter().collect())));
        } else if c == '"' || c == '\'' {
            let (value, next) = string(&chars, i);
            out.push(at(Tok::Str(value)));
            i = next;
        } else if c == '#' {
            let hex: String = chars[i + 1..]
                .iter()
                .take_while(|d| d.is_ascii_hexdigit())
                .collect();
            if hex.len() == 6 || hex.len() == 8 {
                out.push(at(Tok::Color(format!("#{}", hex.to_ascii_lowercase()))));
                i += 1 + hex.len();
            } else {
                bad.get_or_insert((line, col, c));
                i += 1;
            }
        } else if let Some(op) = OPS.iter().find(|op| starts_with(&chars, i, op)) {
            out.push(at(Tok::Op(op)));
            i += op.len();
        } else {
            bad.get_or_insert((line, col, c));
            i += 1;
        }
    }
    (out, bad)
}

fn starts_with(chars: &[char], at: usize, op: &str) -> bool {
    op.chars()
        .enumerate()
        .all(|(k, c)| chars.get(at + k) == Some(&c))
}

fn number(chars: &[char], start: usize) -> (f64, usize) {
    let mut i = start;
    while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
        i += 1;
    }
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        let mut j = i + 1;
        if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
            j += 1;
        }
        if j < chars.len() && chars[j].is_ascii_digit() {
            i = j;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    let text: String = chars[start..i].iter().collect();
    (text.parse().unwrap_or(f64::NAN), i)
}

fn string(chars: &[char], start: usize) -> (String, usize) {
    let quote = chars[start];
    let mut out = String::new();
    let mut i = start + 1;
    while i < chars.len() {
        let c = chars[i];
        if c == quote {
            return (out, i + 1);
        }
        if c == '\\' {
            match chars.get(i + 1) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(*other),
                None => {}
            }
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    (out, i)
}
