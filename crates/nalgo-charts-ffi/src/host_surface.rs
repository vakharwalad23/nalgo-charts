//! The rest of the chart through the host: indicators, sessions, bands, instrument terms, toggles
//! read from the text and number inputs, with an
//! output buffer for what the chart hands back.

use std::str::FromStr;

use nalgo_charts::price::InstrumentTerms;
use nalgo_charts::time::Zone;
use rust_decimal::Decimal;

use super::{ChartHost, ms};

fn decimal(text: &str) -> Option<Option<Decimal>> {
    if text.is_empty() {
        return Some(None);
    }
    Decimal::from_str(text).ok().map(Some)
}

impl ChartHost {
    /// The output text the last call that writes it left, as JSON.
    pub fn out(&self) -> &[u8] {
        &self.out
    }

    pub(super) fn write_out(&mut self, text: &str) {
        self.out.clear();
        self.out.extend_from_slice(text.as_bytes());
    }

    /// Sets the trading sessions from `count` pairs of open and close times in ms in the number
    /// input; pairs with a time out of range or a close before the open are dropped.
    pub fn set_sessions(&mut self, count: usize) {
        let sessions: Vec<(i64, i64)> = self
            .numbers
            .as_chunks::<2>()
            .0
            .iter()
            .take(count)
            .filter_map(|[open, close]| Some((ms(*open)?, ms(*close)?)))
            .filter(|(open, close)| close > open)
            .collect();
        self.chart.set_sessions(&sessions);
    }

    /// Sets the time zones from the number input, as pairs of a moment in ms and the offset in
    /// seconds from it on: `shown` pairs for the clock of the labels, then `exchange` pairs for the
    /// dates of long bars and sessions, or none when they are the same. False when unreadable.
    pub fn set_zones(&mut self, shown: usize, exchange: usize) -> bool {
        let all = self.numbers.get(..(shown + exchange) * 2);
        let Some((a, b)) = all.map(|n| n.split_at(shown * 2)) else {
            return false;
        };
        let b = if exchange == 0 { a } else { b };
        let (Ok(shown), Ok(exchange)) = (Zone::from_numbers(a), Zone::from_numbers(b)) else {
            return false;
        };
        self.chart.set_zones(shown, exchange);
        true
    }

    /// Sets the time zones from `shown\texchange` names in the text input, an empty name of the
    /// exchange for the same one; false when a name is unknown.
    #[cfg(feature = "zones")]
    pub fn set_zone_names(&mut self, text_len: usize) -> bool {
        // As far ahead as a chart shows times past its newest bar
        const AHEAD_MS: i64 = 3 * 365 * nalgo_charts::time::DAY_MS;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        let zones = self.text_value(text_len).and_then(|text| {
            let (shown, exchange) = text.split_once('\t').unwrap_or((text, ""));
            let named = |name: &str| Zone::named(name, 0, now + AHEAD_MS);
            let shown = named(shown)?;
            let exchange = if exchange.is_empty() {
                shown.clone()
            } else {
                named(exchange)?
            };
            Some((shown, exchange))
        });
        let Some((shown, exchange)) = zones else {
            return false;
        };
        self.chart.set_zones(shown, exchange);
        true
    }

    /// Sets how many trades the forming bar holds, on a chart whose bars count them.
    pub fn set_trades(&mut self, trades: u32) {
        self.chart.set_trades(trades);
    }

    /// Sets the running session's open time; a value that is not finite or below zero clears it.
    pub fn set_session_open(&mut self, open_ms: f64) {
        self.chart
            .set_session_open(ms(open_ms).filter(|open| *open >= 0));
    }

    /// Sets the instrument terms from `tick\tupper\tlower` decimals in the text input, empty
    /// limits for none; false when unreadable or the tick is not positive.
    pub fn set_terms(&mut self, text_len: usize) -> bool {
        let Some(text) = self.text_value(text_len) else {
            return false;
        };
        let mut fields = text.split('\t');
        let (Some(tick), Some(upper), Some(lower), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return false;
        };
        let (Some(Some(tick_size)), Some(upper_limit), Some(lower_limit)) =
            (decimal(tick), decimal(upper), decimal(lower))
        else {
            return false;
        };
        if tick_size <= Decimal::ZERO {
            return false;
        }
        self.chart.set_terms(InstrumentTerms {
            tick_size,
            upper_limit,
            lower_limit,
        });
        true
    }

    /// Shows or hides the volume bars.
    pub fn set_volume(&mut self, on: bool) {
        self.chart.settings.volume = on;
    }
}

#[cfg(test)]
#[path = "host_surface_tests.rs"]
mod tests;
