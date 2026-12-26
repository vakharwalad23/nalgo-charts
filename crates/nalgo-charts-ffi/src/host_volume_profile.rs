//! The volume profile for the C ABI.

use nalgo_charts::volume_profile::VolumeProfileChart;

use super::ChartHost;
use crate::abi::with;

impl ChartHost {
    /// Shows the visible range volume profile in `rows` rows (clamped to 4 to 200); 0 hides it.
    pub fn set_volume_profile(&mut self, rows: u32) {
        self.chart
            .set_volume_profile(u16::try_from(rows).unwrap_or(u16::MAX));
    }
}

/// Shows the visible range volume profile in `rows` rows, clamped to 4 to 200; 0 hides it.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_volume_profile(handle: *mut ChartHost, rows: u32) {
    with(handle, (), |h| h.set_volume_profile(rows));
}
