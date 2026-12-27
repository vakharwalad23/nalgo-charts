//! What the trading plugin asks the app to do.

use nalgo_charts_core::chart::Event;
use nalgo_charts_core::json::Json;
use nalgo_charts_core::price::PriceProblem;
use rust_decimal::Decimal;

use crate::{ID, LineButton, LineDrop, OrderType, Side};

/// What trading reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TradingEvent {
    /// A trade line was dropped at a new price.
    Dropped(LineDrop),
    /// A button on a line's label was pressed.
    Button {
        /// Line id.
        id: String,
        /// Button.
        button: LineButton,
    },
    /// A locked line was pressed; the reason says why it cannot move.
    Locked {
        /// Line id.
        id: String,
        /// Why.
        reason: Option<String>,
    },
    /// A click on the price pane while clicks trade: trade at this price.
    TradeAt {
        /// Side armed.
        side: Side,
        /// Price on the tick grid.
        price: Decimal,
        /// Limit below the market for a buy, stop limit above it; the other way for a sell.
        order_type: OrderType,
    },
}

impl Event for TradingEvent {
    fn plugin(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Dropped(_) => "dropped",
            Self::Button { .. } => "button",
            Self::Locked { .. } => "locked",
            Self::TradeAt { .. } => "trade-at",
        }
    }

    fn data(&self) -> Json {
        match self {
            Self::Dropped(drop) => {
                let follower = |(id, price): &(String, Decimal)| {
                    Json::object([
                        ("id", id.as_str().into()),
                        ("price", price.to_string().into()),
                    ])
                };
                Json::object([
                    ("id", drop.id.as_str().into()),
                    ("from", drop.from.to_string().into()),
                    ("to", drop.to.to_string().into()),
                    (
                        "followers",
                        Json::List(drop.followers.iter().map(follower).collect()),
                    ),
                    ("problem", drop.problem.map(PriceProblem::code).into()),
                ])
            }
            Self::Button { id, button } => {
                Json::object([("id", id.as_str().into()), ("button", button.name().into())])
            }
            Self::Locked { id, reason } => Json::object([
                ("id", id.as_str().into()),
                ("reason", reason.as_deref().into()),
            ]),
            Self::TradeAt {
                side,
                price,
                order_type,
            } => Json::object([
                ("side", side.name().into()),
                ("price", price.to_string().into()),
                ("order_type", order_type.name().into()),
            ]),
        }
    }

    fn code(&self) -> u32 {
        match self {
            Self::Dropped(_) => 4,
            Self::Button { .. } => 5,
            Self::Locked { .. } => 6,
            Self::TradeAt { .. } => 7,
        }
    }
}
