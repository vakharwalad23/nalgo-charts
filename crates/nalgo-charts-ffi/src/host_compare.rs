//! Compare series through the host: ids and labels from the text input, bars from the number
//! input.

use super::{ChartHost, ms, rgba};

impl ChartHost {
    /// Adds or replaces a compare series: `id\tlabel` in the text input, `count` bars in the
    /// number input and the colour as `0xrrggbbaa`. False when unreadable or refused.
    pub fn set_compare(&mut self, text_len: usize, count: usize, color: u32) -> bool {
        let Some((id, label)) = self
            .text_value(text_len)
            .and_then(|t| t.split_once('\t'))
            .map(|(id, label)| (id.to_owned(), label.to_owned()))
        else {
            return false;
        };
        let bars = self.bars_from_input(count);
        self.chart.set_compare(&id, &label, rgba(color), &bars)
    }

    /// Removes the compare series whose id is in the text input.
    pub fn remove_compare(&mut self, id_len: usize) -> bool {
        let Some(id) = self.text_value(id_len).map(str::to_owned) else {
            return false;
        };
        self.chart.remove_compare(&id)
    }

    /// A trade on the compare series whose id is in the text input.
    pub fn compare_tick(&mut self, id_len: usize, at_ms: f64, price: f64) -> bool {
        let (Some(id), Some(at)) = (self.text_value(id_len).map(str::to_owned), ms(at_ms)) else {
            return false;
        };
        self.chart.compare_tick(&id, at, price)
    }
}
