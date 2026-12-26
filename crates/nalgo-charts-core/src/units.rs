//! What the price axis reads in: the quoted price, a price times a rate (one lot, another
//! currency), or the change from the first close on screen. The host names the unit; the chart
//! knows no currency of its own.

use crate::json::Json;
use crate::number::price;
use crate::scale::{Reading, Reads};

/// Longest text before or after a number, in characters.
const MAX_AFFIX: usize = 8;
/// Most decimals a unit shows.
const MAX_DECIMALS: f64 = 8.0;

/// What a unit measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitKind {
    /// The price times the rate.
    #[default]
    Price,
    /// The change from the first close on screen, times the rate.
    Change,
    /// The change from the first close on screen as a share of it, times the rate.
    Relative,
}

/// How the digits of a number are grouped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    /// `1234567`.
    #[default]
    None,
    /// `1,234,567`.
    Thousands,
    /// `12,34,567`.
    Indian,
}

/// How large volumes are shortened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortForm {
    /// In full.
    None,
    /// Thousand, lakh and crore.
    #[default]
    Indian,
    /// Thousand, million and billion.
    Western,
}

/// A unit prices read in.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// What it measures.
    pub kind: UnitKind,
    /// Units per quoted price unit, or per whole for a relative change.
    pub rate: f64,
    /// Decimals; `None` follows the instrument's tick.
    pub decimals: Option<usize>,
    /// Before the number, after its sign.
    pub prefix: String,
    /// After the number.
    pub suffix: String,
    /// Digit grouping.
    pub grouping: Grouping,
    /// Volumes in the legend.
    pub short_form: ShortForm,
}

impl Default for Unit {
    fn default() -> Self {
        Self {
            kind: UnitKind::Price,
            rate: 1.0,
            decimals: None,
            prefix: String::new(),
            suffix: String::new(),
            grouping: Grouping::None,
            short_form: ShortForm::Indian,
        }
    }
}

impl Unit {
    /// A unit from its JSON object; a missing field keeps its default. `None` for a field that
    /// does not read or a rate that is not above zero.
    pub fn from_json(raw: &Json) -> Option<Self> {
        let base = Self::default();
        let affix = |name: &str| {
            let text = raw.optional(name, |v| v.text().map(str::to_owned))?;
            let text = text.unwrap_or_default();
            (text.chars().count() <= MAX_AFFIX).then_some(text)
        };
        let rate = raw.optional("rate", Json::number)?.unwrap_or(base.rate);
        let decimals = raw.optional("decimals", |v| {
            let n = v.number()?;
            (0.0..=MAX_DECIMALS).contains(&n).then_some(n as usize)
        })?;
        Some(Self {
            kind: match raw
                .optional("kind", |v| v.text().map(str::to_owned))?
                .as_deref()
            {
                None | Some("price") => UnitKind::Price,
                Some("change") => UnitKind::Change,
                Some("relative") => UnitKind::Relative,
                Some(_) => return None,
            },
            rate: (rate.is_finite() && rate > 0.0).then_some(rate)?,
            decimals,
            prefix: affix("prefix")?,
            suffix: affix("suffix")?,
            grouping: match raw
                .optional("grouping", |v| v.text().map(str::to_owned))?
                .as_deref()
            {
                None | Some("none") => Grouping::None,
                Some("thousands") => Grouping::Thousands,
                Some("indian") => Grouping::Indian,
                Some(_) => return None,
            },
            short_form: match raw
                .optional("short_form", |v| v.text().map(str::to_owned))?
                .as_deref()
            {
                None | Some("indian") => ShortForm::Indian,
                Some("western") => ShortForm::Western,
                Some("none") => ShortForm::None,
                Some(_) => return None,
            },
        })
    }

    /// How a scale maps prices to this unit, with changes counted from `base`; `None` when the
    /// unit counts from a base there is none of.
    pub fn reads(&self, base: f64) -> Option<Reads> {
        let (k, c) = match self.kind {
            UnitKind::Price => (self.rate, 0.0),
            _ if !base.is_finite() => return None,
            UnitKind::Change => (self.rate, -self.rate * base),
            UnitKind::Relative if base == 0.0 => return None,
            UnitKind::Relative => (self.rate / base.abs(), -self.rate * base.signum()),
        };
        Some(Reads {
            kind: Reading::Unit,
            k,
            c,
        })
    }

    /// Whether the unit counts from the first close on screen, which signs its numbers.
    pub const fn is_change(&self) -> bool {
        !matches!(self.kind, UnitKind::Price)
    }

    /// Decimals of its numbers for an instrument whose prices have `price_decimals`.
    pub fn decimals(&self, price_decimals: usize) -> usize {
        self.decimals.unwrap_or(price_decimals)
    }

    /// Appends a number already in this unit.
    pub fn push(&self, out: &mut String, value: f64, decimals: usize) {
        let text = price(value.abs(), decimals);
        // A value that rounds to zero carries no sign
        let zero = text.bytes().all(|b| matches!(b, b'0' | b'.'));
        if value < 0.0 && !zero {
            out.push('-');
        } else if self.is_change() && !zero {
            out.push('+');
        }
        out.push_str(&self.prefix);
        push_grouped(out, &text, self.grouping);
        out.push_str(&self.suffix);
    }

    /// Appends a quoted price in this unit, for a unit that measures prices.
    pub fn push_price(&self, out: &mut String, quoted: f64, price_decimals: usize) {
        self.push(out, quoted * self.rate, self.decimals(price_decimals));
    }

    /// A volume in the unit's short form.
    pub fn volume(&self, v: f64) -> String {
        let steps: &[(f64, usize, &str)] = match self.short_form {
            ShortForm::None => &[],
            ShortForm::Indian => &[(1.0e7, 2, "Cr"), (1.0e5, 2, "L"), (1.0e3, 1, "K")],
            ShortForm::Western => &[(1.0e9, 2, "B"), (1.0e6, 2, "M"), (1.0e3, 1, "K")],
        };
        match steps.iter().find(|(from, _, _)| v.abs() >= *from) {
            Some((by, decimals, name)) => price(v / by, *decimals) + name,
            None => {
                let mut out = String::new();
                push_grouped(&mut out, &whole_or_part(v), self.grouping);
                out
            }
        }
    }
}

// A volume below the first short form: whole, or with three digits that matter for a part of one
fn whole_or_part(v: f64) -> String {
    let mut decimals = 0;
    let mut scaled = v.abs();
    if scaled.fract() > 0.0 {
        decimals = if scaled >= 100.0 { 1 } else { 2 };
        while scaled < 1.0 && decimals < MAX_DECIMALS as usize {
            scaled *= 10.0;
            decimals += 1;
        }
    }
    let text = price(v, decimals);
    if decimals == 0 {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn push_grouped(out: &mut String, text: &str, grouping: Grouping) {
    let whole = text.find('.').unwrap_or(text.len());
    for (i, c) in text.chars().enumerate() {
        let left = whole.saturating_sub(i);
        let split = match grouping {
            Grouping::None => false,
            Grouping::Thousands => left % 3 == 0,
            Grouping::Indian => left == 3 || (left > 3 && left % 2 == 1),
        };
        if i > 0 && left > 0 && split {
            out.push(',');
        }
        out.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(unit: &Unit, value: f64, decimals: usize) -> String {
        let mut out = String::new();
        unit.push(&mut out, value, decimals);
        out
    }

    #[test]
    fn digits_group_the_indian_and_the_western_way() {
        let of = |grouping| Unit {
            grouping,
            ..Unit::default()
        };
        assert_eq!(written(&of(Grouping::None), 12_345_678.5, 2), "12345678.50");
        assert_eq!(
            written(&of(Grouping::Indian), 12_345_678.5, 2),
            "1,23,45,678.50"
        );
        assert_eq!(written(&of(Grouping::Indian), 123_456.0, 0), "1,23,456");
        assert_eq!(written(&of(Grouping::Indian), 999.0, 0), "999");
        assert_eq!(
            written(&of(Grouping::Thousands), 1_234_567.0, 0),
            "1,234,567"
        );
        assert_eq!(written(&of(Grouping::Thousands), 123.25, 2), "123.25");
    }

    #[test]
    fn signs_stand_before_the_currency_and_changes_carry_a_plus() {
        let usd = Unit {
            prefix: "$".into(),
            ..Unit::default()
        };
        assert_eq!(written(&usd, -4.5, 2), "-$4.50");
        assert_eq!(written(&usd, 4.5, 2), "$4.50");
        let change = Unit {
            kind: UnitKind::Change,
            suffix: " pts".into(),
            ..Unit::default()
        };
        assert_eq!(written(&change, 12.0, 1), "+12.0 pts");
        assert_eq!(written(&change, -0.004, 2), "0.00 pts");
    }

    #[test]
    fn volumes_shorten_the_way_the_unit_says() {
        let of = |short_form| Unit {
            short_form,
            grouping: Grouping::Thousands,
            ..Unit::default()
        };
        assert_eq!(of(ShortForm::Indian).volume(2_500_000.0), "25.00L");
        assert_eq!(of(ShortForm::Western).volume(2_500_000.0), "2.50M");
        assert_eq!(of(ShortForm::Western).volume(3.1e9), "3.10B");
        assert_eq!(of(ShortForm::None).volume(2_500_000.0), "2,500,000");
        assert_eq!(of(ShortForm::Indian).volume(12_500.0), "12.5K");
    }

    #[test]
    fn a_unit_reads_from_json_or_is_refused_whole() {
        let read = |text: &str| Unit::from_json(&Json::parse(text).unwrap());
        let unit = read(
            r#"{"kind":"relative","rate":10000,"decimals":1,"suffix":" bp","grouping":"indian","short_form":"western"}"#,
        )
        .unwrap();
        assert_eq!(unit.kind, UnitKind::Relative);
        assert_eq!(unit.decimals, Some(1));
        assert_eq!(unit.short_form, ShortForm::Western);
        assert_eq!(read("{}"), Some(Unit::default()));
        for bad in [
            r#"{"rate":0}"#,
            r#"{"rate":-1}"#,
            r#"{"kind":"volume"}"#,
            r#"{"decimals":12}"#,
            r#"{"prefix":"far too long"}"#,
            r#"{"grouping":"roman"}"#,
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_change_needs_a_base_to_count_from() {
        let change = Unit {
            kind: UnitKind::Change,
            rate: 20.0,
            ..Unit::default()
        };
        let reads = change.reads(100.0).unwrap();
        assert_eq!(reads.of(101.5), 30.0);
        assert_eq!(reads.price(30.0), 101.5);
        assert!(change.reads(0.0).is_some_and(|r| r.of(1.5) == 30.0));
        let relative = Unit {
            kind: UnitKind::Relative,
            rate: 100.0,
            ..Unit::default()
        };
        assert_eq!(relative.reads(0.0), None);
        let below = relative.reads(-10.0).unwrap();
        assert_eq!((below.of(-10.0), below.of(-5.0)), (0.0, 50.0));
    }

    #[test]
    fn part_volumes_keep_the_digits_that_matter() {
        let volume = |v| Unit::default().volume(v);
        assert_eq!(volume(0.25), "0.25");
        assert_eq!(volume(0.000_012_34), "0.0000123");
        assert_eq!(volume(12.345), "12.35");
        assert_eq!(volume(999.94), "999.9");
        assert_eq!(volume(7.0), "7");
        assert_eq!(volume(0.0), "0");
    }
}
