//! What the price axis reads in: the quoted price, a price times a rate (one lot, another
//! currency), or the change from the first close on screen. The host names the unit; the chart
//! knows no currency of its own.

use crate::json::Json;
use crate::locale::Numbers;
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
}

impl Default for Unit {
    fn default() -> Self {
        Self {
            kind: UnitKind::Price,
            rate: 1.0,
            decimals: None,
            prefix: String::new(),
            suffix: String::new(),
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
    pub fn push(&self, out: &mut String, numbers: &Numbers, value: f64, decimals: usize) {
        let text = numbers.text(value.abs(), decimals);
        // A value that rounds to zero carries no sign
        let zero = !text.bytes().any(|b| matches!(b, b'1'..=b'9'));
        if value < 0.0 && !zero {
            out.push('-');
        } else if self.is_change() && !zero {
            out.push('+');
        }
        out.push_str(&self.prefix);
        out.push_str(&text);
        out.push_str(&self.suffix);
    }

    /// Appends a quoted price in this unit, for a unit that measures prices.
    pub fn push_price(&self, out: &mut String, numbers: &Numbers, quoted: f64, decimals: usize) {
        self.push(out, numbers, quoted * self.rate, self.decimals(decimals));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(unit: &Unit, value: f64, decimals: usize) -> String {
        let mut out = String::new();
        unit.push(&mut out, &Numbers::default(), value, decimals);
        out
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
    fn a_unit_reads_from_json_or_is_refused_whole() {
        let read = |text: &str| Unit::from_json(&Json::parse(text).unwrap());
        let unit = read(r#"{"kind":"relative","rate":10000,"decimals":1,"suffix":" bp"}"#).unwrap();
        assert_eq!(unit.kind, UnitKind::Relative);
        assert_eq!(unit.decimals, Some(1));
        assert_eq!(read("{}"), Some(Unit::default()));
        for bad in [
            r#"{"rate":0}"#,
            r#"{"rate":-1}"#,
            r#"{"kind":"volume"}"#,
            r#"{"decimals":12}"#,
            r#"{"prefix":"far too long"}"#,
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
}
