//! Exports for indicators, sessions, bands, terms, trade lines, click trading, toggles,
//! drawings, the output buffer and the event queue.

use std::ptr;

use crate::abi::{len, with, word};
use crate::host::ChartHost;

/// Adds or replaces an indicator from `id\tinputs\tsource` in the text input; 1 when it
/// compiled, else 0 with the error JSON in the output.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_indicator(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_indicator(len(text_len))))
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

/// Sets the time zones from `shown` and then `exchange` pairs in the number input, each a moment in
/// ms and the UTC offset in seconds from it on; without exchange pairs both are the same. 1 when
/// taken, 0 when unreadable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_zones(handle: *mut ChartHost, shown: u32, exchange: u32) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_zones(len(shown), len(exchange)))
    })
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

/// Sets the bands from `from\tto\tlabel` lines in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_bands(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_bands(len(text_len))))
}

/// Sets the instrument terms from `tick\tupper\tlower` in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_terms(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_terms(len(text_len))))
}

/// Sets the trade lines from the client JSON array in the text input; 1 when readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_lines(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_lines(len(text_len))))
}

/// Whether exits follow their entry when it is dragged (1) or stay (0).
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_follow_exits(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_follow_exits(on != 0));
}

/// Arms click trading: 1 buy, 2 sell, anything else off.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_click_trade(handle: *mut ChartHost, side: u32) {
    with(handle, (), |h| h.set_click_trade(side));
}

/// Shows (1) or hides (0) the volume bars.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_volume(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_volume(on != 0));
}

/// Shows (1) or hides (0) the session bands.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_bands_visible(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_bands_visible(on != 0));
}

/// Sets the drawings from a JSON array in the text input; returns how many were kept.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_drawings(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| word(h.set_drawings(len(text_len))))
}

/// Sets the trade marks from a JSON array of `{"time","price","side","label"}` in the text input;
/// returns how many were kept.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_trade_marks(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| word(h.set_trade_marks(len(text_len))))
}

/// Writes the drawings as a JSON array to the output; returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_drawings(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.drawings()))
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
/// 4 line dropped, 5 line button, 6 line locked, 7 trade at, 8 drawing selected.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_next_event(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.next_event().map_or(0, |k| k as u32))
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
        assert_eq!(nalgo_chart_set_indicator(h, 3), 0);
        assert_eq!(nalgo_chart_remove_indicator(h, 3), 0);
        assert_eq!(nalgo_chart_set_indicator_visible(h, 3, 1), 0);
        nalgo_chart_set_sessions(h, 1);
        nalgo_chart_set_trades(h, 1);
        nalgo_chart_set_session_open(h, 1.0);
        assert_eq!(nalgo_chart_set_bands(h, 3), 0);
        assert_eq!(nalgo_chart_set_terms(h, 3), 0);
        assert_eq!(nalgo_chart_set_lines(h, 3), 0);
        nalgo_chart_set_follow_exits(h, 1);
        nalgo_chart_set_click_trade(h, 1);
        nalgo_chart_set_volume(h, 0);
        nalgo_chart_set_bands_visible(h, 0);
        assert_eq!(nalgo_chart_set_drawings(h, 2), 0);
        assert_eq!(nalgo_chart_set_trade_marks(h, 2), 0);
        assert_eq!(nalgo_chart_drawings(h), 0);
        assert!(nalgo_chart_out_text(h).is_null());
        assert_eq!(nalgo_chart_out_len(h), 0);
        assert_eq!(nalgo_chart_next_event(h), 0);
        assert!(nalgo_chart_event_text(h).is_null());
        assert_eq!(nalgo_chart_event_text_len(h), 0);
    }
}
