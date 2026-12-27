//! Exports for indicators, sessions, bands, terms, trade lines, click trading, toggles,
//! drawings, the output buffer and the event queue.

use std::ptr;

use crate::abi::{len, with, word};
use crate::host::ChartHost;

/// Sets the time zones from `shown` and then `exchange` pairs in the number input, each a moment in
/// ms and the UTC offset in seconds from it on; without exchange pairs both are the same. 1 when
/// taken, 0 when unreadable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_zones(handle: *mut ChartHost, shown: u32, exchange: u32) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_zones(len(shown), len(exchange)))
    })
}

/// Sets the time zones from `shown\texchange` IANA names in the text input, an empty name of the
/// exchange for the same one; 1 when both are known.
#[cfg(feature = "zones")]
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_zone_names(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_zone_names(len(text_len))))
}

/// Sets the trading sessions from `count` open and close pairs in the number input.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_sessions(handle: *mut ChartHost, count: u32) {
    with(handle, (), |h| h.set_sessions(len(count)));
}

/// Sets how many trades the forming bar holds, on a chart whose bars count them (`100t`); a loaded
/// bar is taken to hold one.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_trades(handle: *mut ChartHost, trades: u32) {
    with(handle, (), |h| h.set_trades(trades));
}

/// Sets the running session's open time in ms; below zero or not finite clears it.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_session_open(handle: *mut ChartHost, open_ms: f64) {
    with(handle, (), |h| h.set_session_open(open_ms));
}

/// Sets the instrument terms from `tick\tupper\tlower` in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_terms(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_terms(len(text_len))))
}

/// Shows (1) or hides (0) the volume bars.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_volume(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_volume(on != 0));
}

/// The output text, valid until the next call that writes it.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_out_text(handle: *mut ChartHost) -> *const u8 {
    with(handle, ptr::null(), |h| h.out().as_ptr())
}

/// The length of the output text.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_out_len(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.out().len()))
}

/// Takes the oldest queued event: 0 none, 1 alert moved, 2 alert requested, 3 alert fired,
/// 4 line dropped, 5 line button, 6 line locked, 7 trade at, 8 drawing selected, 9 pattern
/// selected, 10 an event of any other plugin.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_next_event(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.next_event().unwrap_or(0))
}

/// The JSON text of the event last taken, valid until the next take.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_event_text(handle: *mut ChartHost) -> *const u8 {
    with(handle, ptr::null(), |h| h.event_text().as_ptr())
}

/// The length of the event text.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_event_text_len(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.event_text().len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_handle_answers_neutral_values() {
        let h = ptr::null_mut();
        nalgo_chart_set_sessions(h, 1);
        nalgo_chart_set_trades(h, 1);
        nalgo_chart_set_session_open(h, 1.0);
        assert_eq!(nalgo_chart_set_terms(h, 3), 0);
        nalgo_chart_set_volume(h, 0);
        assert!(nalgo_chart_out_text(h).is_null());
        assert_eq!(nalgo_chart_out_len(h), 0);
        assert_eq!(nalgo_chart_next_event(h), 0);
        assert!(nalgo_chart_event_text(h).is_null());
        assert_eq!(nalgo_chart_event_text_len(h), 0);
    }
}
