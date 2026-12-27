//! Order lines, click trading and trade marks through the host, read from the text input.

use nalgo_charts::json::Json;
use nalgo_charts::trading::{Side, TradeLine, TradingChart, parse_trade_marks};

use super::ChartHost;
use crate::abi::{len, with, word};

impl ChartHost {
    /// Sets the trade lines from the client JSON array in the text input; false when it is not
    /// one, and then the lines stay as they were.
    pub fn set_lines(&mut self, text_len: usize) -> bool {
        let Some(lines) = self
            .text_value(text_len)
            .and_then(Json::parse)
            .and_then(|raw| raw.list()?.iter().map(TradeLine::from_json).collect())
        else {
            return false;
        };
        self.chart.set_lines(lines);
        true
    }

    /// Whether the stop loss and target of a group follow their entry.
    pub fn set_follow_exits(&mut self, on: bool) {
        self.chart.set_follow_exits(on);
    }

    /// Arms click trading: 1 buy, 2 sell, anything else off.
    pub fn set_click_trade(&mut self, side: u32) {
        self.chart.set_click_trade(match side {
            1 => Some(Side::Buy),
            2 => Some(Side::Sell),
            _ => None,
        });
    }

    /// Sets the trade marks from a JSON array of `{"time","price","side","label"}` in the text
    /// input, dropping unusable ones; returns how many were kept.
    pub fn set_trade_marks(&mut self, text_len: usize) -> usize {
        let Some(raw) = self.text_value(text_len).and_then(Json::parse) else {
            return 0;
        };
        self.chart.set_trade_marks(parse_trade_marks(&raw))
    }
}

/// Sets the trade lines from the client JSON array in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_lines(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_lines(len(text_len))))
}

/// Whether exits follow their entry when it is dragged (1) or stay (0).
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_follow_exits(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_follow_exits(on != 0));
}

/// Arms click trading: 1 buy, 2 sell, anything else off.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_click_trade(handle: *mut ChartHost, side: u32) {
    with(handle, (), |h| h.set_click_trade(side));
}

/// Sets the trade marks from a JSON array of `{"time","price","side","label"}` in the text input;
/// returns how many were kept.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_trade_marks(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| word(h.set_trade_marks(len(text_len))))
}

#[cfg(test)]
#[path = "host_trading_tests.rs"]
mod tests;
