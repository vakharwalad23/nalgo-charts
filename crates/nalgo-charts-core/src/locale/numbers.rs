//! Digit groups, separators and short forms.

use super::words::{self, Words};
use crate::json::Json;
use crate::number;

/// Most decimals a volume below one shows.
const MOST_PART_DECIMALS: usize = 8;

/// How the digits of a number are grouped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    /// `1234567`.
    None,
    /// `1,234,567`.
    #[default]
    Thousands,
    /// `12,34,567`.
    Indian,
}

/// How large volumes are shortened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortForm {
    /// In full.
    None,
    /// Thousand, million and billion.
    #[default]
    Western,
    /// Thousand, lakh and crore.
    Indian,
}

/// How numbers are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// Digit groups.
    pub grouping: Grouping,
    /// Between the groups.
    pub group: char,
    /// Before the decimals.
    pub decimal: char,
    /// Volumes in the legend.
    pub short_form: ShortForm,
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            grouping: Grouping::Thousands,
            group: ',',
            decimal: '.',
            short_form: ShortForm::Western,
        }
    }
}

fn one_char(raw: &Json) -> Option<char> {
    let mut chars = raw.text()?.chars();
    chars.next().filter(|_| chars.next().is_none())
}

impl Numbers {
    /// Numbers from their JSON object; a missing field keeps its default. `None` for a field that
    /// does not read.
    pub fn from_json(raw: &Json) -> Option<Self> {
        if !matches!(raw, Json::Object(_)) {
            return None;
        }
        let base = Self::default();
        Some(Self {
            grouping: raw
                .optional("grouping", |v| match v.text()? {
                    "none" => Some(Grouping::None),
                    "thousands" => Some(Grouping::Thousands),
                    "indian" => Some(Grouping::Indian),
                    _ => None,
                })?
                .unwrap_or(base.grouping),
            group: raw.optional("group", one_char)?.unwrap_or(base.group),
            decimal: raw.optional("decimal", one_char)?.unwrap_or(base.decimal),
            short_form: raw
                .optional("short_form", |v| match v.text()? {
                    "none" => Some(ShortForm::None),
                    "western" => Some(ShortForm::Western),
                    "indian" => Some(ShortForm::Indian),
                    _ => None,
                })?
                .unwrap_or(base.short_form),
        })
    }

    /// A number with a fixed number of decimals.
    pub fn text(&self, value: f64, decimals: usize) -> String {
        let mut out = String::with_capacity(16);
        self.push(&mut out, value, decimals);
        out
    }

    /// Appends a number with a fixed number of decimals.
    pub fn push(&self, out: &mut String, value: f64, decimals: usize) {
        let start = out.len();
        number::push_price(out, value, decimals);
        self.dress(out, start);
    }

    /// The fewest decimals that tell a number apart, as ratios are written.
    pub fn shortest(&self, value: f64) -> String {
        let mut out = number::shortest(value).unwrap_or_default();
        self.dress(&mut out, 0);
        out
    }

    /// A volume in its short form; a part of one keeps the digits that matter.
    pub fn volume(&self, v: f64, words: &Words) -> String {
        let steps: &[_] = match self.short_form {
            ShortForm::None => &[],
            ShortForm::Western => &[
                (1.0e9, 2, words::BILLION),
                (1.0e6, 2, words::MILLION),
                (1.0e3, 1, words::THOUSAND),
            ],
            ShortForm::Indian => &[
                (1.0e7, 2, words::CRORE),
                (1.0e5, 2, words::LAKH),
                (1.0e3, 1, words::THOUSAND),
            ],
        };
        match steps.iter().find(|(from, _, _)| v.abs() >= *from) {
            Some((by, decimals, name)) => {
                let mut out = self.text(v / by, *decimals);
                out.push_str(words.text(*name));
                out
            }
            None => {
                let mut out = whole_or_part(v);
                self.dress(&mut out, 0);
                out
            }
        }
    }

    // Puts the separators into the plain number that starts at `start`
    fn dress(&self, out: &mut String, start: usize) {
        let text = out.get(start..).unwrap_or_default();
        let digits = start + usize::from(text.starts_with('-'));
        let point = text.find('.').map(|at| start + at);
        if let Some(at) = point.filter(|_| self.decimal != '.') {
            out.remove(at);
            out.insert(at, self.decimal);
        }
        if self.grouping == Grouping::None {
            return;
        }
        let (mut at, mut step) = (point.unwrap_or(out.len()), 3);
        while at > digits + step {
            at -= step;
            out.insert(at, self.group);
            if self.grouping == Grouping::Indian {
                step = 2;
            }
        }
    }
}

fn whole_or_part(v: f64) -> String {
    let mut scaled = v.abs();
    if scaled.fract() == 0.0 {
        return number::price(v, 0);
    }
    let mut decimals = if scaled >= 100.0 { 1 } else { 2 };
    while scaled < 1.0 && decimals < MOST_PART_DECIMALS {
        scaled *= 10.0;
        decimals += 1;
    }
    let text = number::price(v, decimals);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_group_the_western_and_the_indian_way() {
        let of = |grouping| Numbers {
            grouping,
            ..Numbers::default()
        };
        for (value, decimals, western, indian) in [
            (1_234_567.891, 2, "1,234,567.89", "12,34,567.89"),
            (-123_456.0, 0, "-123,456", "-1,23,456"),
            (1_000.0, 0, "1,000", "1,000"),
            (999.5, 1, "999.5", "999.5"),
            (-999.0, 0, "-999", "-999"),
            (0.000_012_34, 8, "0.00001234", "0.00001234"),
        ] {
            assert_eq!(of(Grouping::Thousands).text(value, decimals), western);
            assert_eq!(of(Grouping::Indian).text(value, decimals), indian);
        }
        assert_eq!(of(Grouping::None).text(1_234_567.0, 0), "1234567");
        assert_eq!(of(Grouping::Thousands).text(f64::NAN, 2), "-");
    }

    #[test]
    fn numbers_read_from_json_or_are_refused_whole() {
        let read = |text: &str| Numbers::from_json(&Json::parse(text).unwrap());
        assert_eq!(read("{}"), Some(Numbers::default()));
        let indian = read(r#"{"grouping":"indian","short_form":"indian"}"#).unwrap();
        assert_eq!(indian.text(1_234_567.0, 0), "12,34,567");
        for bad in [
            r#"{"grouping":"roman"}"#,
            r#"{"short_form":1}"#,
            r#"{"group":""}"#,
            r#"{"decimal":"::"}"#,
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn separators_are_any_character() {
        let french = Numbers {
            group: '\u{202f}',
            decimal: ',',
            ..Numbers::default()
        };
        assert_eq!(french.text(-1_234_567.5, 2), "-1\u{202f}234\u{202f}567,50");
        assert_eq!(french.shortest(0.618), "0,618");
    }

    #[test]
    fn volumes_shorten_and_parts_keep_their_digits() {
        let words = Words::default();
        let western = |v| Numbers::default().volume(v, &words);
        assert_eq!(western(2_500_000_000.0), "2.50B");
        assert_eq!(western(1_250_000.0), "1.25M");
        assert_eq!(western(12_345.0), "12.3K");
        assert_eq!(western(0.25), "0.25");
        assert_eq!(western(0.000_012_34), "0.0000123");
        assert_eq!(western(12.345), "12.35");
        assert_eq!(western(999.94), "999.9");
        assert_eq!(western(7.0), "7");
        assert_eq!(western(0.0), "0");
        let of = |short_form, v| {
            Numbers {
                short_form,
                ..Numbers::default()
            }
            .volume(v, &words)
        };
        assert_eq!(of(ShortForm::Indian, 25_000_000.0), "2.50Cr");
        assert_eq!(of(ShortForm::Indian, 2_500_000.0), "25.00L");
        assert_eq!(of(ShortForm::Indian, 12_500.0), "12.5K");
        assert_eq!(of(ShortForm::None, 12_345_678.0), "12,345,678");
    }
}
