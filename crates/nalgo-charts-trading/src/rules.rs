//! The sides and order types of a trade line, and the type an entry picked on the chart takes.

use rust_decimal::Decimal;

/// Buy or sell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Buy.
    Buy,
    /// Sell.
    Sell,
}

impl Side {
    /// Its name in events, the one a trade line or a trade mark is given with too.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }
}

/// The order types an entry picked on the chart can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderType {
    /// Waits at the price.
    Limit,
    /// Triggers at the price, then waits as a limit.
    StopLimit,
}

impl OrderType {
    /// Its name in events.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::StopLimit => "stop-limit",
        }
    }
}

/// The order type of an entry at a price picked on the chart: a buy at or below the last price
/// waits as a limit and above it as a stop; a sell the other way round.
pub fn entry_type_at(side: Side, price: Decimal, ltp: Option<Decimal>) -> OrderType {
    let Some(ltp) = ltp else {
        return OrderType::Limit;
    };
    let limit = match side {
        Side::Buy => price <= ltp,
        Side::Sell => price >= ltp,
    };
    if limit {
        OrderType::Limit
    } else {
        OrderType::StopLimit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    #[test]
    fn picks_limit_or_stop_limit_by_where_the_entry_sits_against_the_market() {
        let ltp = Some(dec!(110));
        assert_eq!(entry_type_at(Side::Buy, dec!(100), ltp), OrderType::Limit);
        assert_eq!(
            entry_type_at(Side::Buy, dec!(120), ltp),
            OrderType::StopLimit
        );
        assert_eq!(entry_type_at(Side::Sell, dec!(120), ltp), OrderType::Limit);
        assert_eq!(
            entry_type_at(Side::Sell, dec!(100), ltp),
            OrderType::StopLimit
        );
        assert_eq!(entry_type_at(Side::Buy, dec!(120), None), OrderType::Limit);
    }

    #[test]
    fn sides_and_types_have_the_names_events_carry() {
        assert_eq!(Side::Buy.name(), "buy");
        assert_eq!(OrderType::StopLimit.name(), "stop-limit");
    }
}
