//! A small JSON reader and writer for the texts a host passes: trade lines, drawings, events and
//! an indicator's plan. The general library would add about a tenth to the WebAssembly module.

use std::fmt::{self, Write};

use crate::number;

/// Deepest nesting read; every text the chart takes is far shallower.
const MAX_DEPTH: usize = 32;

/// A JSON value; numbers are floats, exact for every whole number up to 2^53.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string.
    Text(String),
    /// An array.
    List(Vec<Json>),
    /// An object's fields in order.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Reads one value with nothing but whitespace around it; `None` when it is not JSON.
    pub fn parse(text: &str) -> Option<Self> {
        let mut r = Reader { text, at: 0 };
        let value = r.value(0)?;
        r.space();
        (r.at == text.len()).then_some(value)
    }

    /// A field of an object, the last one when a name repeats.
    pub fn get(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Object(fields) => fields.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The items of an array.
    pub fn list(&self) -> Option<&[Self]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    /// The text of a string.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(t),
            _ => None,
        }
    }

    /// A copy of the text, when it is one.
    pub fn text_owned(&self) -> Option<String> {
        self.text().map(str::to_owned)
    }

    /// A number.
    pub const fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// `true` or `false`.
    pub const fn bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// A field that may be missing or null: `None` when it holds something `read` refuses.
    pub fn optional<T>(&self, name: &str, read: impl Fn(&Self) -> Option<T>) -> Option<Option<T>> {
        match self.get(name) {
            None | Some(Self::Null) => Some(None),
            Some(v) => read(v).map(Some),
        }
    }

    /// An object from its fields.
    pub fn object<const N: usize>(mut fields: [(&str, Self); N]) -> Self {
        Self::taken(&mut fields)
    }

    // Compiled once instead of once per number of fields
    #[inline(never)]
    fn taken(fields: &mut [(&str, Self)]) -> Self {
        let take = |(name, value): &mut (&str, Self)| {
            ((*name).to_owned(), std::mem::replace(value, Self::Null))
        };
        Self::Object(fields.iter_mut().map(take).collect())
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl<T: Into<Self>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("null"),
            Self::Bool(b) => f.write_str(if *b { "true" } else { "false" }),
            Self::Number(n) => match number::shortest(*n) {
                Some(text) => f.write_str(&text),
                None => f.write_str("null"),
            },
            Self::Text(t) => write_text(f, t),
            Self::List(items) => {
                f.write_char('[')?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    item.fmt(f)?;
                }
                f.write_char(']')
            }
            Self::Object(fields) => {
                f.write_char('{')?;
                for (i, (name, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write_text(f, name)?;
                    f.write_char(':')?;
                    value.fmt(f)?;
                }
                f.write_char('}')
            }
        }
    }
}

fn write_text(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    f.write_char('"')?;
    for c in text.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            c if u32::from(c) < 0x20 => write!(f, "\\u{:04x}", u32::from(c))?,
            c => f.write_char(c)?,
        }
    }
    f.write_char('"')
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn word(&mut self, word: &str, value: Json) -> Option<Json> {
        self.text.get(self.at..)?.starts_with(word).then(|| {
            self.at += word.len();
            value
        })
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.space();
        match self.peek()? {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::Text),
            b'[' => {
                let mut items = Vec::new();
                self.items(b']', |r| {
                    items.push(r.value(depth + 1)?);
                    Some(())
                })?;
                Some(Json::List(items))
            }
            b'{' => {
                let mut fields = Vec::new();
                self.items(b'}', |r| {
                    r.space();
                    let name = r.string()?;
                    r.space();
                    if !r.take(b':') {
                        return None;
                    }
                    fields.push((name, r.value(depth + 1)?));
                    Some(())
                })?;
                Some(Json::Object(fields))
            }
            _ => self.number(),
        }
    }

    // The comma separated items between an opening byte and `close`
    fn items(&mut self, close: u8, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.space();
        if self.take(close) {
            return Some(());
        }
        loop {
            item(self)?;
            self.space();
            if self.take(close) {
                return Some(());
            }
            if !self.take(b',') {
                return None;
            }
        }
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Option<Json> {
        let from = self.at;
        self.take(b'-');
        let leading_zero = self.peek() == Some(b'0');
        let whole = self.digits();
        if whole == 0 || (leading_zero && whole > 1) {
            return None;
        }
        if self.take(b'.') && self.digits() == 0 {
            return None;
        }
        if self.take(b'e') || self.take(b'E') {
            if !self.take(b'+') {
                self.take(b'-');
            }
            if self.digits() == 0 {
                return None;
            }
        }
        let value = number::parse(self.text.get(from..self.at)?)?;
        value.is_finite().then_some(Json::Number(value))
    }

    fn string(&mut self) -> Option<String> {
        if !self.take(b'"') {
            return None;
        }
        let mut out = String::new();
        loop {
            let from = self.at;
            while !matches!(self.peek()?, b'"' | b'\\' | 0..=0x1f) {
                self.at += 1;
            }
            out.push_str(self.text.get(from..self.at)?);
            if self.take(b'"') {
                return Some(out);
            }
            if !self.take(b'\\') {
                return None;
            }
            let escape = self.peek()?;
            self.at += 1;
            out.push(match escape {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => self.unicode()?,
                _ => return None,
            });
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4)?;
        self.at += 4;
        let hex = digits.bytes().all(|b| b.is_ascii_hexdigit());
        hex.then(|| u32::from_str_radix(digits, 16).ok()).flatten()
    }

    // The character of a `\u` escape, two escapes for one outside the basic plane
    fn unicode(&mut self) -> Option<char> {
        let first = self.hex()?;
        if !(0xd800..0xdc00).contains(&first) {
            return char::from_u32(first);
        }
        if !(self.take(b'\\') && self.take(b'u')) {
            return None;
        }
        let second = self.hex()?;
        (0xdc00..0xe000)
            .contains(&second)
            .then(|| char::from_u32(0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn same(a: &Json, b: &Value) -> bool {
        match (a, b) {
            (Json::Null, Value::Null) => true,
            (Json::Bool(a), Value::Bool(b)) => a == b,
            (Json::Number(a), Value::Number(b)) => Some(*a) == b.as_f64(),
            (Json::Text(a), Value::String(b)) => a == b,
            (Json::List(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            }
            (Json::Object(_), Value::Object(b)) => {
                b.iter().all(|(k, v)| a.get(k).is_some_and(|a| same(a, v)))
            }
            _ => false,
        }
    }

    #[test]
    fn it_accepts_and_refuses_what_the_general_library_does() {
        let cases = [
            "null",
            " true ",
            "[]",
            "{}",
            "[1,2 , 3]",
            "-0",
            "0.5e-3",
            "1E+2",
            "1792122300000",
            "24500.05",
            r#""a\"b\\c\/\b\f\n\r\t\u20b9\ud83d\ude00""#,
            r#"{"a":{"b":[null,false,"x"]},"c":-1.25}"#,
            r#"{"a":1,"a":2}"#,
            "",
            "nul",
            "[1,]",
            "[1 2]",
            "{\"a\"}",
            "{\"a\":1,}",
            "{a:1}",
            "01",
            "1.",
            ".5",
            "+1",
            "1e",
            "--1",
            "\"open",
            "\"\\x\"",
            "\"\\ud83d\"",
            "\"\\ude00\"",
            "\"\\u12g4\"",
            "\"\\u+123\"",
            "\"tab\tinside\"",
            "[1] 2",
            "1e999",
        ];
        for text in cases {
            let ours = Json::parse(text);
            match serde_json::from_str::<Value>(text) {
                Ok(theirs) => assert!(ours.is_some_and(|o| same(&o, &theirs)), "{text}"),
                Err(_) => assert_eq!(ours, None, "{text}"),
            }
        }
    }

    #[test]
    fn what_it_writes_the_general_library_reads_back() {
        let value = Json::object([
            ("time", Json::Number(1_792_122_300_000.0)),
            ("price", Json::Number(24_510.55)),
            ("text", "a \"quoted\"\\ line\n\u{1}\u{20b9}".into()),
            ("none", Json::from(None::<String>)),
            ("nan", Json::Number(f64::NAN)),
            ("list", Json::List(vec![Json::Bool(true), Json::Null])),
        ]);
        let text = value.to_string();
        let read: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(read["time"], serde_json::json!(1_792_122_300_000_i64));
        assert_eq!(read["price"], serde_json::json!(24_510.55));
        assert_eq!(read["text"], "a \"quoted\"\\ line\n\u{1}\u{20b9}");
        assert!(read["none"].is_null() && read["nan"].is_null());
        assert_eq!(read["list"], serde_json::json!([true, null]));
    }

    #[test]
    fn deep_nesting_is_refused_without_overflowing() {
        assert!(Json::parse(&format!("{}{}", "[".repeat(20), "]".repeat(20))).is_some());
        assert_eq!(Json::parse(&"[".repeat(100_000)), None);
    }
}
