//! What a strategy trades: products, expiries, strikes and universes.

use serde::{Deserialize, Serialize};

use super::Expr;

/// Order product.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    /// Same day.
    #[default]
    Intraday,
    /// Cash delivery.
    Delivery,
    /// Derivatives carried overnight.
    Carryforward,
    /// Bought on margin.
    Mtf,
}

impl Product {
    /// Keyword.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Intraday => "intraday",
            Self::Delivery => "delivery",
            Self::Carryforward => "carryforward",
            Self::Mtf => "mtf",
        }
    }

    /// Every product.
    pub const ALL: [Self; 4] = [
        Self::Intraday,
        Self::Delivery,
        Self::Carryforward,
        Self::Mtf,
    ];
}

/// Which expiry a selector picks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cycle", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expiry {
    /// The nth weekly expiry not yet settled.
    Weekly {
        /// 0 is the nearest.
        n: u32,
    },
    /// The nth monthly expiry not yet settled.
    Monthly {
        /// 0 is the nearest.
        n: u32,
    },
    /// The nth expiry of any cycle.
    Nearest {
        /// 0 is the nearest.
        n: u32,
    },
    /// A fixed date.
    Date {
        /// `YYYY-MM-DD`.
        date: String,
    },
}

/// Which strike an option selector picks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum Strike {
    /// Listed strikes from ATM: `atm`, `atm + 2`, `atm - 1`.
    Atm {
        /// Steps from ATM, positive above.
        offset: Expr,
    },
    /// In the money by n strikes.
    Itm {
        /// Strikes.
        n: Expr,
    },
    /// Out of the money by n strikes.
    Otm {
        /// Strikes.
        n: Expr,
    },
    /// Nearest strike to ATM plus these points.
    Points {
        /// Points, signed.
        value: Expr,
    },
    /// Nearest strike to the reference price moved by this percent.
    Percent {
        /// Percent, signed.
        value: Expr,
    },
    /// Exactly this strike.
    Strike {
        /// Strike price.
        value: Expr,
    },
    /// Nearest absolute delta.
    Delta {
        /// From 0 to 1.
        value: Expr,
    },
    /// Nearest last price, or nearest at or below, or at or above.
    Premium {
        /// Money.
        value: Expr,
        /// `below` or `above`; nearest either way when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side: Option<PremiumSide>,
    },
}

/// Side of a premium selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PremiumSide {
    /// At or below the value.
    Below,
    /// At or above the value.
    Above,
}

/// Call or put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Right {
    /// Call.
    Call,
    /// Put.
    Put,
}

/// Where universe members come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum UniverseSource {
    /// Members of an index, by the index key.
    Members {
        /// Index key, such as `INDEX.X`.
        index: String,
    },
    /// A fixed list of instrument keys.
    List {
        /// Keys.
        keys: Vec<String>,
    },
}
