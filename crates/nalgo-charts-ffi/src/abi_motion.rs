//! Exports of smooth live motion: the host turns smoothing on and steps it once per display
//! frame, asking for the next frame while anything still glides.

use crate::abi::with;
use crate::host::ChartHost;

/// Turns smoothing on with a glide time constant of `ms` milliseconds, or off with zero.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_smoothing(handle: *mut ChartHost, ms: f64) {
    with(handle, (), |h| h.set_smoothing(ms));
}

/// Steps the glides to the frame time `now_ms` (monotonic milliseconds, best the display's
/// frame time); bit 1 draw again, 2 step again on the next frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_advance(handle: *mut ChartHost, now_ms: f64) -> u32 {
    with(handle, 0, |h| h.advance(now_ms))
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;
    use crate::abi::{nalgo_chart_free, nalgo_chart_new};

    #[test]
    fn a_smoothing_host_glides_a_tick_and_stops_asking_for_frames() {
        let h = nalgo_chart_new();
        let host = unsafe { &mut *h };
        host.resize(600.0, 400.0);
        let bars = [1_700_000_000_000.0, 100.0, 101.0, 99.0, 100.5, 10.0];
        let n = host.numbers(bars.len());
        n.copy_from_slice(&bars);
        host.load(1, true);
        nalgo_chart_set_smoothing(h, 40.0);
        assert_eq!(nalgo_chart_advance(h, 0.0), 0);
        host.tick(1_700_000_001_000.0, 100.9, 0.0);
        let mut now = 0.0;
        let mut frames = 0;
        loop {
            now += 1000.0 / 60.0;
            let bits = nalgo_chart_advance(h, now);
            assert_eq!(bits & 1, 1);
            frames += 1;
            if bits & crate::MOVING == 0 {
                break;
            }
            assert!(frames < 60);
        }
        assert!(frames > 5, "{frames}");
        assert_eq!(nalgo_chart_advance(h, now + 20.0), 0);
        nalgo_chart_set_smoothing(h, 0.0);
        assert_eq!(nalgo_chart_advance(h, now + 40.0), 0);
        nalgo_chart_free(h);
    }

    #[test]
    fn a_null_handle_answers_zero() {
        nalgo_chart_set_smoothing(ptr::null_mut(), 40.0);
        assert_eq!(nalgo_chart_advance(ptr::null_mut(), 1.0), 0);
    }
}
