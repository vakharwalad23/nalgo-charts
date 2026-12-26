//! Bricks through the host.

use nalgo_charts::renko::RenkoChart;

use super::ChartHost;
use crate::abi::with;

impl ChartHost {
    /// The size of a Renko brick, NaN for any other type.
    pub fn brick_size(&self) -> f64 {
        self.chart.brick_size().unwrap_or(f64::NAN)
    }
}

/// The size of a Renko brick, NaN for any other type.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_brick_size(handle: *mut ChartHost) -> f64 {
    with(handle, f64::NAN, |h| h.brick_size())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_handle_has_no_bricks() {
        assert!(nalgo_chart_brick_size(std::ptr::null_mut()).is_nan());
    }
}
