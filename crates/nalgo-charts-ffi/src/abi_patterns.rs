//! Exports of the chart pattern overlay.

use crate::abi::with;
use crate::host::ChartHost;

/// Shows the chart patterns of the scales whose bits are set (1 small, 2 medium, 4 large) with
/// at least `min_quality` (1 to 10); no bit hides them.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_patterns(handle: *mut ChartHost, scales: u32, min_quality: u32) {
    with(handle, (), |h| h.set_patterns(scales, min_quality));
}

/// Selects the pattern `id` and brings it on screen, with its event queued; 1 when it is on the
/// loaded bars.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_focus_pattern(handle: *mut ChartHost, id: f64) -> u32 {
    with(handle, 0, |h| u32::from(h.focus_pattern(id)))
}

/// Lets go of the selected pattern; 1 when one was.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_clear_pattern(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.clear_pattern()))
}

/// Adds the selected pattern's lines as trend lines; 1 when the drawings changed.
#[cfg(feature = "drawings")]
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_copy_pattern(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.copy_pattern()))
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;

    #[test]
    fn a_null_handle_answers_zero() {
        let h = ptr::null_mut();
        nalgo_chart_set_patterns(h, 7, 5);
        assert_eq!(nalgo_chart_focus_pattern(h, 1.0), 0);
        assert_eq!(nalgo_chart_clear_pattern(h), 0);
        assert_eq!(nalgo_chart_copy_pattern(h), 0);
    }
}
