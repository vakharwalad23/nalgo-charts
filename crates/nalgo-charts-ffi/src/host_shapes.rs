//! Shapes of the app's own through the host, as JSON in the text input.

use nalgo_charts::json::Json;
use nalgo_charts::shapes::{Shape, ShapesChart};

use super::ChartHost;
use crate::abi::{len, with, word};

impl ChartHost {
    /// Shows the shapes of a JSON array in place of the earlier ones, dropping those that do not
    /// read; returns how many were kept.
    pub fn set_shapes(&mut self, text_len: usize) -> usize {
        let raw = self.text_value(text_len).and_then(Json::parse);
        let list = raw.as_ref().and_then(Json::list).unwrap_or_default();
        let shapes = list.iter().filter_map(Shape::from_json).collect();
        self.chart.set_shapes(shapes);
        self.chart.shapes().len()
    }

    /// Adds the shape of a JSON object, or changes the one of its id; false when it does not read
    /// or the chart is full.
    pub fn put_shape(&mut self, text_len: usize) -> bool {
        let raw = self.text_value(text_len).and_then(Json::parse);
        let shape = raw.as_ref().and_then(Shape::from_json);
        shape.is_some_and(|shape| self.chart.put_shape(shape))
    }

    /// Removes the shape whose id is in the text input.
    pub fn remove_shape(&mut self, id_len: usize) -> bool {
        let id = self.text_value(id_len).map(str::to_owned);
        id.is_some_and(|id| self.chart.remove_shape(&id))
    }
}

/// Shows the shapes of a JSON array in the text input in place of the earlier ones; returns how
/// many were kept.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_shapes(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| word(h.set_shapes(len(text_len))))
}

/// Adds the shape of a JSON object in the text input, or changes the one of its id; 1 when taken.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_put_shape(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.put_shape(len(text_len))))
}

/// Removes the shape whose id is in the text input; 1 when there was one.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_remove_shape(handle: *mut ChartHost, id_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.remove_shape(len(id_len))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_handle_answers_neutral_values() {
        let h = std::ptr::null_mut();
        assert_eq!(nalgo_chart_set_shapes(h, 4), 0);
        assert_eq!(nalgo_chart_put_shape(h, 4), 0);
        assert_eq!(nalgo_chart_remove_shape(h, 4), 0);
    }
}
