//! Saving a chart and putting it back, and undo and redo across its plugins.

use nalgo_charts::json::Json;

use super::ChartHost;
use crate::abi::{len, with, word};

impl ChartHost {
    /// Writes what the reader changed as a JSON object to the output and returns its length.
    pub fn save_state(&mut self) -> usize {
        let text = self.chart.save_state().to_string();
        self.write_out(&text);
        text.len()
    }

    /// Takes back the last change of any plugin; false when there is none.
    pub fn undo(&mut self) -> bool {
        self.chart.undo().redraw
    }

    /// Makes the last undone change again; false when there is none.
    pub fn redo(&mut self) -> bool {
        self.chart.redo().redraw
    }

    /// Puts back the saved state in the text input; false, with nothing changed, when it does not
    /// read.
    pub fn restore_state(&mut self, text_len: usize) -> bool {
        let state = self.text_value(text_len).and_then(Json::parse);
        state.is_some_and(|state| self.chart.restore_state(&state))
    }
}

/// Writes what the reader changed as a JSON object to the output, to save it; returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_save_state(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.save_state()))
}

/// Puts back the saved state in the text input, over the bars and with the indicator module
/// loaded; 1 when it read.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_restore_state(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.restore_state(len(text_len))))
}

/// Takes back the last change, such as one to a drawing; 1 when there was one, so the state needs
/// saving.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_undo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.undo()))
}

/// Makes the last undone change again; 1 when there was one.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_redo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.redo()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn give(host: &mut ChartHost, text: &str) -> usize {
        host.text_input(text.len()).copy_from_slice(text.as_bytes());
        text.len()
    }

    #[test]
    fn a_chart_saves_to_the_output_and_reads_it_back() {
        let mut host = ChartHost::new();
        let odd = r#"{"version":1,"panes":{},"plugins":{"other":[1]}}"#;
        let len = give(&mut host, odd);
        assert!(host.restore_state(len));
        let len = host.save_state();
        assert_eq!(host.out().len(), len);
        let saved = String::from_utf8(host.out().to_vec()).unwrap();
        assert!(saved.contains(r#""other":[1]"#), "{saved}");
        for not in ["", "{", "[]"] {
            let len = give(&mut host, not);
            assert!(!host.restore_state(len), "{not}");
        }
    }

    #[test]
    fn a_null_handle_answers_neutral_values() {
        let h = std::ptr::null_mut();
        assert_eq!(nalgo_chart_save_state(h), 0);
        assert_eq!(nalgo_chart_restore_state(h, 4), 0);
        assert_eq!((nalgo_chart_undo(h), nalgo_chart_redo(h)), (0, 0));
    }
}
