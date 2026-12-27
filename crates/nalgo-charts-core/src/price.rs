//! Exact prices: a float price from the chart becomes a decimal on the tick grid before anything
//! is sent.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::number;

// Places kept of a dropped pixel's float price: enough to snap to a tick of 0.00000001
const FLOAT_PLACES: usize = 12;

/// What the chart needs to know about the charted instrument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstrumentTerms {
    /// Price step.
    pub tick_size: Decimal,
    /// Highest price an order may have.
    pub upper_limit: Option<Decimal>,
    /// Lowest price an order may have; without one, prices go to zero and below.
    pub lower_limit: Option<Decimal>,
}

impl Default for InstrumentTerms {
    fn default() -> Self {
        Self {
            tick_size: Decimal::new(1, 2),
            upper_limit: None,
            lower_limit: None,
        }
    }
}

impl InstrumentTerms {
    /// Decimals the tick shows, which every price label uses.
    pub fn decimals(&self) -> u32 {
        self.tick_size.scale()
    }
}

/// A float price from the chart as an exact decimal; `None` for NaN, infinity or more
/// digits than a decimal holds.
pub fn from_chart(price: f64) -> Option<Decimal> {
    number::price(price, FLOAT_PLACES).parse().ok()
}

/// The nearest multiple of the tick with the tick's decimals; `None` for a tick that is not
/// above zero.
pub fn snap_to_tick(price: Decimal, tick: Decimal) -> Option<Decimal> {
    if tick <= Decimal::ZERO {
        return None;
    }
    let steps = price
        .checked_div(tick)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    let mut snapped = steps.checked_mul(tick)?;
    snapped.rescale(tick.scale());
    if snapped.is_zero() {
        // A price just under zero must not read "-0.00"
        snapped.set_sign_positive(true);
    }
    Some(snapped)
}

/// `price` moved by `to - from`, snapped to the tick; `None` past what a decimal
/// holds.
pub fn shift_price(price: Decimal, from: Decimal, to: Decimal, tick: Decimal) -> Option<Decimal> {
    snap_to_tick(price.checked_add(to.checked_sub(from)?)?, tick)
}

/// Why a price is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProblem {
    /// Above the instrument's upper limit.
    AboveUpperLimit,
    /// Below the instrument's lower limit.
    BelowLowerLimit,
    /// Not a number the chart can write exactly.
    Unreadable,
}

impl PriceProblem {
    /// The code hosts read, to show the reason in their own words.
    pub const fn code(self) -> &'static str {
        match self {
            Self::AboveUpperLimit => "above_upper_limit",
            Self::BelowLowerLimit => "below_lower_limit",
            Self::Unreadable => "unreadable",
        }
    }
}

/// Why the instrument refuses a price, or `None` within its limits.
pub fn limit_problem(price: Decimal, terms: &InstrumentTerms) -> Option<PriceProblem> {
    if terms.upper_limit.is_some_and(|upper| price > upper) {
        Some(PriceProblem::AboveUpperLimit)
    } else if terms.lower_limit.is_some_and(|lower| price < lower) {
        Some(PriceProblem::BelowLowerLimit)
    } else {
        None
    }
}

/// A decimal price as a float for drawing.
pub fn to_f64(d: Decimal) -> f64 {
    number::parse(&d.to_string()).unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    fn snapped(price: f64, tick: Decimal) -> Option<String> {
        snap_to_tick(from_chart(price)?, tick).map(|d| d.to_string())
    }

    #[test]
    fn snaps_a_float_chart_price_to_the_tick_with_the_tick_decimals() {
        let tick = dec!(0.05);
        assert_eq!(snapped(101.024_999_9, tick).as_deref(), Some("101.00"));
        assert_eq!(snapped(101.026, tick).as_deref(), Some("101.05"));
        assert_eq!(snapped(0.1 + 0.2, tick).as_deref(), Some("0.30"));
        assert_eq!(snapped(2450.3, dec!(1)).as_deref(), Some("2450"));
        assert_eq!(snapped(f64::NAN, tick), None);
        assert_eq!(snap_to_tick(dec!(10), Decimal::ZERO), None);
    }

    #[test]
    fn shifts_a_price_by_the_distance_another_moved() {
        let tick = dec!(0.05);
        assert_eq!(
            shift_price(dec!(90), dec!(100), dec!(102.5), tick).map(|d| d.to_string()),
            Some("92.50".into())
        );
        assert_eq!(
            shift_price(dec!(5), dec!(100), dec!(90), tick),
            Some(dec!(-5))
        );
    }

    #[test]
    fn prices_reach_zero_and_below() {
        let tick = dec!(0.05);
        assert_eq!(snapped(0.01, tick).as_deref(), Some("0.00"));
        assert_eq!(snapped(-0.01, tick).as_deref(), Some("0.00"));
        assert_eq!(snapped(-37.63, tick).as_deref(), Some("-37.65"));
    }

    #[test]
    fn ticks_go_from_a_hundred_millionth_to_a_thousand() {
        let small = dec!(0.00000001);
        assert_eq!(
            snapped(0.000_012_340_4, small).as_deref(),
            Some("0.00001234")
        );
        assert_eq!(
            snapped(68_123.123_456_78, small).as_deref(),
            Some("68123.12345678")
        );
        assert_eq!(snapped(1_234_567.0, dec!(1000)).as_deref(), Some("1235000"));
    }

    #[test]
    fn checks_the_price_limits() {
        let terms = InstrumentTerms {
            tick_size: dec!(0.05),
            upper_limit: Some(dec!(500)),
            lower_limit: Some(dec!(-1)),
        };
        let problem = |price| limit_problem(price, &terms);
        assert_eq!(problem(dec!(501)), Some(PriceProblem::AboveUpperLimit));
        assert_eq!(problem(dec!(-1.05)), Some(PriceProblem::BelowLowerLimit));
        assert_eq!(problem(dec!(-1)), None);
        assert_eq!(limit_problem(dec!(-900), &InstrumentTerms::default()), None);
    }

    #[test]
    fn decimals_follow_the_tick() {
        let mut terms = InstrumentTerms::default();
        assert_eq!(terms.decimals(), 2);
        terms.tick_size = dec!(1);
        assert_eq!(terms.decimals(), 0);
        terms.tick_size = dec!(0.10);
        assert_eq!(terms.decimals(), 2);
        terms.tick_size = dec!(0.0025);
        assert_eq!(terms.decimals(), 4);
    }
}
