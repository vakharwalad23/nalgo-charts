//! Exports of pointer, wheel and pinch input and of the cursor it asks for. Event times are
//! milliseconds of any monotonic clock.

use crate::abi::with;
use crate::host::ChartHost;
use crate::host::input::Spot;

/// A pointer event at a time; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_pointer(
    handle: *mut ChartHost,
    kind: u32,
    id: i32,
    device: u32,
    x: f64,
    y: f64,
    at_ms: f64,
) -> u32 {
    let spot = Spot { x, y, at_ms };
    with(handle, 0, |h| h.pointer(kind, id, device, spot).0)
}

/// A wheel or trackpad scroll at a time; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_wheel(
    handle: *mut ChartHost,
    dx: f64,
    dy: f64,
    x: f64,
    y: f64,
    at_ms: f64,
) -> u32 {
    let spot = Spot { x, y, at_ms };
    with(handle, 0, |h| h.wheel(dx, dy, spot).0)
}

/// A trackpad pinch that scales by `factor` about a point; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_pinch(handle: *mut ChartHost, factor: f64, x: f64, y: f64) -> u32 {
    with(handle, 0, |h| h.pinch(factor, x, y).0)
}

/// The cursor after the last pointer event: 0 crosshair, 1 rows, 2 move, 3 grabbing, 4 press.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_cursor(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.cursor())
}

/// 1 while the press in progress holds something to move or place.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_holding(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.holding()))
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;
    use crate::abi::{nalgo_chart_free, nalgo_chart_new};
    use crate::abi_motion::{nalgo_chart_advance, nalgo_chart_set_smoothing};
    use crate::{Flags, MOVING, WANTS_HISTORY};

    const FRAME: f64 = 1000.0 / 60.0;

    fn loaded(count: usize) -> *mut ChartHost {
        let h = nalgo_chart_new();
        let host = unsafe { &mut *h };
        host.resize(864.0, 500.0);
        let rows = host.numbers(count * 6);
        for (i, row) in rows.as_chunks_mut::<6>().0.iter_mut().enumerate() {
            let mid = 100.0 + (i as f64 * 0.1).sin();
            *row = [i as f64 * 60_000.0, mid, mid + 1.0, mid - 1.0, mid, 1.0];
        }
        host.load(count, false);
        nalgo_chart_set_smoothing(h, 40.0);
        h
    }

    #[test]
    fn a_flick_moves_on_after_the_release_and_asks_for_history() {
        let h = loaded(450);
        assert_eq!(nalgo_chart_advance(h, 0.0), 0);
        nalgo_chart_pointer(h, 0, 1, 1, 200.0, 200.0, 0.0);
        for k in 1..=6 {
            let k = f64::from(k);
            nalgo_chart_pointer(h, 1, 1, 1, 200.0 + 50.0 * k, 200.0, FRAME * k);
        }
        assert_eq!(nalgo_chart_holding(h), 0, "a pan holds nothing");
        nalgo_chart_pointer(h, 2, 1, 1, 500.0, 200.0, FRAME * 6.0);
        let (mut now, mut seen, mut frames) = (FRAME * 6.0, 0, 0);
        loop {
            now += FRAME;
            let bits = nalgo_chart_advance(h, now);
            seen |= bits;
            frames += 1;
            if bits & MOVING == 0 {
                break;
            }
        }
        assert!(frames > 30, "{frames}");
        assert_ne!(seen & WANTS_HISTORY, 0);
        nalgo_chart_free(h);
    }

    #[test]
    fn a_pinch_zooms_and_the_cursor_follows_the_mouse() {
        let h = loaded(700);
        assert_ne!(nalgo_chart_pinch(h, 1.1, 300.0, 200.0) & Flags::REDRAW, 0);
        assert_ne!(
            nalgo_chart_wheel(h, 0.0, -4.0, 300.0, 200.0, 1.0) & Flags::REDRAW,
            0
        );
        nalgo_chart_pointer(h, 1, 1, 0, 300.0, 200.0, 2.0);
        assert_eq!(nalgo_chart_cursor(h), 0);
        nalgo_chart_pointer(h, 1, 1, 0, 840.0, 200.0, 3.0);
        assert_eq!(nalgo_chart_cursor(h), 1);
        nalgo_chart_pointer(h, 0, 1, 0, 840.0, 200.0, 4.0);
        assert_eq!(nalgo_chart_holding(h), 1, "the price axis is held");
        nalgo_chart_free(h);
    }

    #[test]
    fn a_null_handle_answers_zero() {
        let h = ptr::null_mut();
        assert_eq!(nalgo_chart_pointer(h, 0, 1, 0, 1.0, 1.0, 0.0), 0);
        assert_eq!(nalgo_chart_wheel(h, 1.0, 1.0, 1.0, 1.0, 0.0), 0);
        assert_eq!(nalgo_chart_pinch(h, 1.1, 1.0, 1.0), 0);
        assert_eq!(nalgo_chart_cursor(h), 0);
        assert_eq!(nalgo_chart_holding(h), 0);
    }
}
