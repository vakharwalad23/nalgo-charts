//! Alert lines through the host, set from the text input.

use std::str::FromStr;

use rust_decimal::Decimal;

use super::ChartHost;

impl ChartHost {
    /// Adds or replaces an alert from `id\tlabel\tprice\ttriggered` in the text input, the price
    /// a decimal string and triggered `0` or `1`. False when unreadable or refused.
    pub fn set_alert(&mut self, text_len: usize) -> bool {
        let Some(text) = self.text_value(text_len) else {
            return false;
        };
        let mut fields = text.split('\t');
        let (Some(id), Some(label), Some(price), Some(triggered), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return false;
        };
        let Ok(price) = Decimal::from_str(price) else {
            return false;
        };
        let triggered = match triggered {
            "0" => false,
            "1" => true,
            _ => return false,
        };
        let (id, label) = (id.to_owned(), label.to_owned());
        self.chart.set_alert(&id, &label, price, triggered)
    }

    /// Removes the alert whose id is in the text input.
    pub fn remove_alert(&mut self, id_len: usize) -> bool {
        let Some(id) = self.text_value(id_len).map(str::to_owned) else {
            return false;
        };
        self.chart.remove_alert(&id)
    }
}
