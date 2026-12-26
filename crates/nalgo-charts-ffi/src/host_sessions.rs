//! Shaded time ranges for the C ABI.

use nalgo_charts::sessions::{SessionsChart, TimeBand};

use super::ChartHost;
use crate::abi::{len, with};

impl ChartHost {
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

    /// Shows or hides the session bands.
    pub fn set_bands_visible(&mut self, on: bool) {
        self.chart.set_bands_visible(on);
    }
}

/// Sets the bands from `from\tto\tlabel` lines in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_bands(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_bands(len(text_len))))
}

/// Shows (1) or hides (0) the session bands.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_bands_visible(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_bands_visible(on != 0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_handle_answers_neutral_values() {
        let h = std::ptr::null_mut();
        assert_eq!(nalgo_chart_set_bands(h, 3), 0);
        nalgo_chart_set_bands_visible(h, 0);
    }
}
