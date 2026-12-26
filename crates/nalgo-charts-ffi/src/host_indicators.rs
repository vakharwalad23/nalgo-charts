//! Indicators through the host: added, shown, colored and removed, and why a text was refused.

use nalgo_charts::indicators::{IndicatorError, IndicatorsChart};
use nalgo_charts::json::Json;
use nalgo_charts::paint::Rgba;

use super::ChartHost;
use crate::abi::{len, with};

impl ChartHost {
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

    /// Writes what compiling `inputs\tsource` in the text input for this chart finds to the output,
    /// without showing it: `{"diagnostics", "summary"}`. False when the inputs do not read.
    #[cfg(feature = "nsl")]
    pub fn check_indicator(&mut self, text_len: usize) -> bool {
        self.out.clear();
        let timeframe = self.chart.timeframe().to_owned();
        let checked = self.text_value(text_len).and_then(|text| {
            let (inputs, source) = text.split_once('\t')?;
            nalgo_charts::indicators::check(source, &timeframe, inputs)
        });
        checked.is_some_and(|answer| {
            self.write_out(&answer);
            true
        })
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
        self.chart.set_indicator_visible(&id, on)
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
        self.chart.set_indicator_colors(id, colors)
    }

    // `diagnostics` is a JSON array already
    fn write_refusal(&mut self, error: &str, diagnostics: &str) {
        let error = Json::from(error);
        self.write_out(&format!(
            "{{\"error\":{error},\"diagnostics\":{diagnostics}}}"
        ));
    }
}

/// Adds or replaces an indicator from `id\tinputs\tsource` in the text input; 1 when it
/// compiled, else 0 with the error JSON in the output.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_indicator(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_indicator(len(text_len))))
}

/// Compiles `inputs\tsource` in the text input without showing it and writes the diagnostics and
/// the summary to the output; 0 when the inputs do not read.
#[cfg(feature = "nsl")]
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_check_indicator(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.check_indicator(len(text_len))))
}

/// Removes the indicator whose id is in the text input; 1 when one was removed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_remove_indicator(handle: *mut ChartHost, id_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.remove_indicator(len(id_len))))
}

/// Shows (1) or hides (0) the indicator whose id is in the text input; 1 when it exists.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_indicator_visible(
    handle: *mut ChartHost,
    id_len: u32,
    on: u32,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_indicator_visible(len(id_len), on != 0))
    })
}

/// Sets an indicator's plot colors from `id\tcolor,color,...` in the text input; 1 when it
/// exists.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_indicator_colors(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_indicator_colors(len(text_len)))
    })
}

#[cfg(test)]
#[path = "host_indicators_tests.rs"]
mod tests;
