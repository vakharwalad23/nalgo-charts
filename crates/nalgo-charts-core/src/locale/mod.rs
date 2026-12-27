//! How the chart writes numbers and words. The host sets both; English and western digit groups
//! are the defaults.

mod numbers;
pub mod words;

pub use numbers::{Grouping, Numbers, ShortForm};
pub use words::{Word, Words};

use crate::json::Json;

/// The unit a span of no time reads in: minutes.
const NO_TIME: usize = 2;

/// The numbers and words of one language and region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locale {
    /// Digits, separators and short forms.
    pub numbers: Numbers,
    /// Every text the chart draws.
    pub words: Words,
}

impl Locale {
    /// A locale from its JSON document, `{"numbers": {..}, "words": {..}}`; what is missing keeps
    /// its default. `None` when a field holds something it cannot.
    pub fn from_json(doc: &Json) -> Option<Self> {
        if !matches!(doc, Json::Object(_)) {
            return None;
        }
        Some(Self {
            numbers: doc
                .optional("numbers", Numbers::from_json)?
                .unwrap_or_default(),
            words: doc.optional("words", Words::from_json)?.unwrap_or_default(),
        })
    }

    /// A percent; a signed one starts with `+` when it is above zero.
    pub fn percent(&self, value: f64, decimals: usize, signed: bool) -> String {
        let mut text = self.numbers.text(value.abs(), decimals);
        // A value that rounds to zero carries no sign
        if text.bytes().any(|b| matches!(b, b'1'..=b'9')) {
            if value < 0.0 {
                text.insert(0, '-');
            } else if signed {
                text.insert(0, '+');
            }
        }
        self.words.fill(words::PERCENT, &[("n", &text)])
    }

    /// A length of time in its two largest units: `3d 4h`, `2h 15m`, `45m`, `1s 250ms`.
    pub fn span(&self, ms: i64) -> String {
        let ms = ms.unsigned_abs();
        let units = [
            (words::DAYS, ms / 86_400_000),
            (words::HOURS, ms / 3_600_000 % 24),
            (words::MINUTES, ms / 60_000 % 60),
            (words::SECONDS, ms / 1_000 % 60),
            (words::MILLISECONDS, ms % 1_000),
        ];
        let first = units.iter().position(|(_, n)| *n > 0).unwrap_or(NO_TIME);
        let mut out = String::new();
        for (k, (word, n)) in units.iter().enumerate().skip(first).take(2) {
            if k == first || *n > 0 {
                if k > first {
                    out.push(' ');
                }
                out.push_str(&self.words.fill(*word, &[("n", &n.to_string())]));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_reads_whole_or_not_at_all() {
        let read = |doc: &str| Locale::from_json(&Json::parse(doc).unwrap());
        assert_eq!(read("{}"), Some(Locale::default()));
        let german = read(
            r#"{"numbers":{"group":".","decimal":","},"words":{"percent":"{n} %","days":"{n} T"}}"#,
        )
        .unwrap();
        assert_eq!(german.percent(1234.5, 2, true), "+1.234,50 %");
        assert_eq!(german.span(90_000_000), "1 T 1h");
        for bad in [
            "[]",
            r#"{"words":[]}"#,
            r#"{"words":{"open":5}}"#,
            r#"{"numbers":{"group":"too long"}}"#,
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn percents_sign_what_is_not_zero() {
        let l = Locale::default();
        assert_eq!(l.percent(1.5, 2, true), "+1.50%");
        assert_eq!(l.percent(1.5, 2, false), "1.50%");
        assert_eq!(l.percent(-1.5, 2, false), "-1.50%");
        assert_eq!(l.percent(-0.001, 2, true), "0.00%");
    }

    #[test]
    fn spans_show_their_two_largest_units() {
        let l = Locale::default();
        for (ms, text) in [
            (0, "0m"),
            (350, "350ms"),
            (1_250, "1s 250ms"),
            (45 * 60_000, "45m"),
            (-(2 * 60 + 15) * 60_000, "2h 15m"),
            (3 * 86_400_000, "3d"),
            ((3 * 24 + 4) * 3_600_000, "3d 4h"),
        ] {
            assert_eq!(l.span(ms), text);
        }
    }
}
