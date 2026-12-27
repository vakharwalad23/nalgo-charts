//! Exact prices: a float price from the chart becomes a decimal on the tick grid before anything
//! is sent.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::number;

// A dropped pixel converts to a float price; eight places keep that float exact enough to snap
const FLOAT_PLACES: u32 = 8;

/// What the chart needs to know about the charted instrument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstrumentTerms {
    /// Price step.
    pub tick_size: Decimal,
    /// Highest price the exchange takes today.
    pub upper_circuit: Option<Decimal>,
    /// Lowest price the exchange takes today.
    pub lower_circuit: Option<Decimal>,
}

impl Default for InstrumentTerms {
    fn default() -> Self {
        Self {
            tick_size: Decimal::new(5, 2),
            upper_circuit: None,
            lower_circuit: None,
        }
    }
}

impl InstrumentTerms {
    /// Decimals the tick shows, which every price label uses.
    pub fn decimals(&self) -> u32 {
        self.tick_size.scale()
    }
}

/// A float price from the chart as an exact decimal; `None` for NaN, infinity or non-positive.
pub fn from_chart(price: f64) -> Option<Decimal> {
    if !price.is_finite() || price <= 0.0 {
        return None;
    }
    number::price(price, FLOAT_PLACES as usize).parse().ok()
}

/// The nearest multiple of the tick with the tick's decimals; `None` when not positive.
pub fn snap_to_tick(price: Decimal, tick: Decimal) -> Option<Decimal> {
    if tick <= Decimal::ZERO {
        return None;
    }
    let steps = price
        .checked_div(tick)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    if steps <= Decimal::ZERO {
        return None;
    }
    let mut snapped = steps.checked_mul(tick)?;
    snapped.rescale(tick.scale());
    Some(snapped)
}

/// `price` moved by `to - from`, snapped to the tick; `None` when the result is not positive.
pub fn shift_price(price: Decimal, from: Decimal, to: Decimal, tick: Decimal) -> Option<Decimal> {
    snap_to_tick(price.checked_add(to.checked_sub(from)?)?, tick)
}

/// Why a price is refused for the instrument, or `None` within the circuit limits.
pub fn circuit_problem(price: Decimal, terms: &InstrumentTerms) -> Option<String> {
    if let Some(upper) = terms.upper_circuit
        && price > upper
    {
        return Some(format!("{price} is above the upper circuit {upper}"));
    }
    if let Some(lower) = terms.lower_circuit
        && price < lower
    {
        return Some(format!("{price} is below the lower circuit {lower}"));
    }
    None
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
        assert_eq!(snapped(0.01, tick), None);
        assert_eq!(snapped(-3.0, tick), None);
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
        assert_eq!(shift_price(dec!(5), dec!(100), dec!(90), tick), None);
    }

    #[test]
    fn checks_the_circuit_limits() {
        let terms = InstrumentTerms {
            tick_size: dec!(0.05),
            upper_circuit: Some(dec!(500)),
            lower_circuit: Some(dec!(1)),
        };
        assert!(
            circuit_problem(dec!(501), &terms)
                .unwrap()
                .contains("upper circuit")
        );
        assert!(
            circuit_problem(dec!(0.01), &terms)
                .unwrap()
                .contains("lower circuit")
        );
        assert_eq!(circuit_problem(dec!(250), &terms), None);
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
