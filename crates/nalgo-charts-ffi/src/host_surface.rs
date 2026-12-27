//! The rest of the chart through the host: indicators, sessions, bands, instrument terms, trade
//! lines, click trading, toggles and drawings, read from the text and number inputs, with an
//! output buffer for what the chart hands back.

use std::str::FromStr;

use nalgo_charts_core::bands::TimeBand;
use nalgo_charts_core::chart::parse_trade_marks;
use nalgo_charts_core::drawings::{drawings_json, parse_drawings};
use nalgo_charts_core::indicators::IndicatorError;
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::Rgba;
use nalgo_charts_core::trading::{InstrumentTerms, Side, TradeLine};
use nalgo_charts_time::Zone;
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

    // `diagnostics` is a JSON array already
    fn write_refusal(&mut self, error: &str, diagnostics: &str) {
        let error = Json::from(error);
        self.write_out(&format!(
            "{{\"error\":{error},\"diagnostics\":{diagnostics}}}"
        ));
    }

    /// Adds or replaces an indicator from `id\tinputs\tsource` in the text input, inputs a JSON
    /// object or empty. On a compile error returns false and writes `{"error", "diagnostics"}`
    /// to the output.
    pub fn set_indicator(&mut self, text_len: usize) -> bool {
        self.out.clear();
        let Some((id, inputs, source)) = self.text_value(text_len).and_then(|t| {
            let (id, rest) = t.split_once('\t')?;
            let (inputs, source) = rest.split_once('\t')?;
            Some((id.to_owned(), inputs.to_owned(), source.to_owned()))
        }) else {
            return false;
        };
        if id.is_empty() {
            return false;
        }
        match self.chart.set_indicator(&id, &source, &inputs) {
            Ok(()) => true,
            Err(e) => {
                match &e {
                    IndicatorError::Invalid(diagnostics) => {
                        self.write_refusal("invalid", diagnostics);
                    }
                    IndicatorError::Inputs => self.write_refusal("inputs_invalid", "[]"),
                    IndicatorError::Unavailable => self.write_refusal("unavailable", "[]"),
                    IndicatorError::Timeframe(_) | IndicatorError::NotAnIndicator => {
                        self.write_refusal(&e.to_string(), "[]");
                    }
                }
                false
            }
        }
    }

    /// Removes the indicator whose id is in the text input.
    pub fn remove_indicator(&mut self, id_len: usize) -> bool {
        let Some(id) = self.text_value(id_len).map(str::to_owned) else {
            return false;
        };
        self.chart.remove_indicator(&id)
    }

    /// Shows or hides the indicator whose id is in the text input.
    pub fn set_indicator_visible(&mut self, id_len: usize, on: bool) -> bool {
        let Some(id) = self.text_value(id_len).map(str::to_owned) else {
            return false;
        };
        match self.chart.indicator_mut(&id) {
            Some(indicator) => {
                indicator.visible = on;
                true
            }
            None => false,
        }
    }

    /// Sets the user's plot colors of an indicator from `id\tcolor,color,...` in the text input,
    /// one `#rrggbb` per plot or an empty entry for the plot's own color; false when there is no
    /// such indicator.
    pub fn set_indicator_colors(&mut self, text_len: usize) -> bool {
        let Some(text) = self.text_value(text_len).map(str::to_owned) else {
            return false;
        };
        let (id, list) = text.split_once('\t').unwrap_or((text.as_str(), ""));
        let colors: Vec<Option<Rgba>> = if list.is_empty() {
            Vec::new()
        } else {
            list.split(',').map(Rgba::parse).collect()
        };
        match self.chart.indicator_mut(id) {
            Some(indicator) => {
                indicator.colors = colors;
                true
            }
            None => false,
        }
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

    /// Sets how many trades the forming bar holds, on a chart whose bars count them.
    pub fn set_trades(&mut self, trades: u32) {
        self.chart.set_trades(trades);
    }

    /// Sets the running session's open time; a value that is not finite or below zero clears it.
    pub fn set_session_open(&mut self, open_ms: f64) {
        self.chart
            .set_session_open(ms(open_ms).filter(|open| *open >= 0));
    }

    /// Sets the bands from `from\tto\tlabel` lines in the text input; false when a line is
    /// unreadable, and then the bands stay as they were.
    pub fn set_bands(&mut self, text_len: usize) -> bool {
        let Some(text) = self.text_value(text_len) else {
            return false;
        };
        let mut bands = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let mut fields = line.splitn(3, '\t');
            let (Some(from), Some(to), Some(label)) = (fields.next(), fields.next(), fields.next())
            else {
                return false;
            };
            let (Ok(from), Ok(to)) = (from.parse::<i64>(), to.parse::<i64>()) else {
                return false;
            };
            if to <= from {
                return false;
            }
            bands.push(TimeBand {
                from,
                to,
                label: label.to_owned(),
            });
        }
        self.chart.set_bands(bands);
        true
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
        self.chart.settings.click_trade = match side {
            1 => Some(Side::Buy),
            2 => Some(Side::Sell),
            _ => None,
        };
    }

    /// Shows or hides the volume bars.
    pub fn set_volume(&mut self, on: bool) {
        self.chart.settings.volume = on;
    }

    /// Shows or hides the session bands.
    pub fn set_bands_visible(&mut self, on: bool) {
        self.chart.settings.bands = on;
    }

    /// Sets the drawings from a JSON array in the text input, dropping unusable ones as the
    /// stored loader does; returns how many were kept.
    pub fn set_drawings(&mut self, text_len: usize) -> usize {
        let Some(raw) = self.text_value(text_len).and_then(Json::parse) else {
            return 0;
        };
        let drawings = parse_drawings(&raw);
        let kept = drawings.len();
        self.chart.set_drawings(drawings);
        kept
    }

    /// Sets the trade marks from a JSON array of `{"time","price","side","label"}` in the text
    /// input, dropping unusable ones; returns how many were kept.
    pub fn set_trade_marks(&mut self, text_len: usize) -> usize {
        let Some(raw) = self.text_value(text_len).and_then(Json::parse) else {
            return 0;
        };
        self.chart.set_trade_marks(parse_trade_marks(&raw))
    }

    /// Writes the drawings as a JSON array to the output and returns its length.
    pub fn drawings(&mut self) -> usize {
        let text = drawings_json(self.chart.drawings()).to_string();
        self.write_out(&text);
        self.out.len()
    }
}

#[cfg(test)]
#[path = "host_surface_tests.rs"]
mod tests;
