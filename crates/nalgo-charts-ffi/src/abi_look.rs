//! Exports of how the chart looks: series type, scale mode, the look document and the quote.

use crate::abi::{len, with};
use crate::host::ChartHost;

/// Sets the price axis mode: 0 linear, 1 log, 2 percent, 3 indexed to 100.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_scale_mode(handle: *mut ChartHost, mode: u32) {
    with(handle, (), |h| h.set_scale_mode(mode));
}

/// Sets how the price series is drawn: 0 candles, 1 hollow candles, 2 bars, 3 Heikin Ashi, 4 line,
/// 5 area, 6 baseline, 7 step line, 8 Renko.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_chart_type(handle: *mut ChartHost, kind: u32) {
    with(handle, (), |h| h.set_chart_type(kind));
}

/// Takes the look document (JSON) in the text input; 1 when it was readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_look(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_look(len(text_len))))
}

/// Sets the best bid, the best ask and the previous close, NaN for one without a value; 1 when
/// the chart needs drawing again.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_quote(
    handle: *mut ChartHost,
    bid: f64,
    ask: f64,
    previous_close: f64,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_quote(bid, ask, previous_close))
    })
}

/// Takes the locale document (JSON) in the text input: `numbers` with `grouping`, `group`,
/// `decimal` and `short_form`, and `words`, the texts by key; 1 when it was readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_locale(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_locale(len(text_len))))
}

/// Makes the change to drawings the object (JSON) in the text input asks for: a look, text, lock,
/// order, copy or removal; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_edit_drawings(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| h.edit_drawings(len(text_len)).0)
}

/// The size of a Renko brick, NaN for any other type.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_brick_size(handle: *mut ChartHost) -> f64 {
    with(handle, f64::NAN, |h| h.brick_size())
}

/// The highest price on screen, or the lowest when `top` is 0; NaN before bars load.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_screen_price(handle: *mut ChartHost, top: u32) -> f64 {
    with(handle, f64::NAN, |h| h.screen_price(top != 0))
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;
    use crate::abi::{nalgo_chart_free, nalgo_chart_new};

    fn look(h: *mut ChartHost, doc: &str) -> u32 {
        let host = unsafe { &mut *h };
        host.text_input(doc.len()).copy_from_slice(doc.as_bytes());
        nalgo_chart_look(h, u32::try_from(doc.len()).unwrap())
    }

    #[test]
    fn a_look_quote_and_brick_size_reach_the_chart_and_outlive_a_configure() {
        let h = nalgo_chart_new();
        let host = unsafe { &mut *h };
        host.resize(600.0, 400.0);
        assert!(nalgo_chart_screen_price(h, 1).is_nan());
        let bars: Vec<f64> = (0..60)
            .flat_map(|i| {
                let mid = 100.0 + f64::from(i % 9);
                let at = 1_700_000_000_000.0 + f64::from(i) * 60_000.0;
                [at, mid, mid + 1.0, mid - 1.0, mid, 10.0]
            })
            .collect();
        host.numbers(bars.len()).copy_from_slice(&bars);
        host.load(60, true);
        assert_eq!(look(h, r#"{"labels":{"bid_ask":true},"text":13}"#), 1);
        assert_eq!(look(h, r#"{"text":"big"}"#), 0);
        assert_eq!(look(h, "not json"), 0);
        assert_eq!(nalgo_chart_quote(h, 104.0, f64::NAN, 0.0), 1);
        assert_eq!(nalgo_chart_quote(h, 104.0, f64::NAN, 0.0), 0);
        host.render();
        assert!(String::from_utf8_lossy(&host.frame().text).contains("104.00"));
        assert!(nalgo_chart_brick_size(h).is_nan());
        for mode in [2, 0] {
            nalgo_chart_set_scale_mode(h, mode);
            let (low, high) = (
                nalgo_chart_screen_price(h, 0),
                nalgo_chart_screen_price(h, 1),
            );
            assert!(low <= 99.0 && low > 90.0, "{low}");
            assert!((109.0..120.0).contains(&high), "{high}");
        }
        nalgo_chart_set_chart_type(h, 8);
        assert!(nalgo_chart_brick_size(h) > 0.0);
        nalgo_chart_set_scale_mode(h, 3);
        assert!(host.render() > 0);
        host.text_input(2).copy_from_slice(b"5m");
        assert!(host.configure(300_000.0, 2));
        // The same document again changes nothing, so the look was kept
        assert_eq!(look(h, r#"{"labels":{"bid_ask":true},"text":13}"#), 1);
        nalgo_chart_free(h);
    }

    #[test]
    fn a_change_to_drawings_tells_the_host_to_save() {
        let h = nalgo_chart_new();
        let host = unsafe { &mut *h };
        let saved = r#"[{"id":"a","tool":"arrowUp","points":[{"timestamp":1,"value":2}]}]"#;
        let write = |doc: &str| {
            let host = unsafe { &mut *h };
            host.text_input(doc.len()).copy_from_slice(doc.as_bytes());
            u32::try_from(doc.len()).unwrap()
        };
        write(saved);
        assert_eq!(host.set_drawings(saved.len()), 1);
        let n = write(r#"{"id":"a","locked":true}"#);
        let flags = nalgo_chart_edit_drawings(h, n);
        assert_ne!(flags & crate::Flags::DRAWINGS_CHANGED, 0);
        let n = write(r#"{"id":"a","locked":true}"#);
        assert_eq!(
            nalgo_chart_edit_drawings(h, n) & crate::Flags::DRAWINGS_CHANGED,
            0
        );
        let n = write("[]x");
        assert_eq!(nalgo_chart_edit_drawings(h, n), 0);
        nalgo_chart_free(h);
    }

    #[test]
    fn a_null_handle_answers_zero() {
        let h = ptr::null_mut();
        assert_eq!(nalgo_chart_edit_drawings(h, 4), 0);
        assert_eq!(nalgo_chart_look(h, 4), 0);
        assert_eq!(nalgo_chart_quote(h, 1.0, 2.0, 3.0), 0);
        assert!(nalgo_chart_brick_size(h).is_nan());
        assert!(nalgo_chart_screen_price(h, 1).is_nan());
        nalgo_chart_set_scale_mode(h, 1);
        nalgo_chart_set_chart_type(h, 1);
    }
}
