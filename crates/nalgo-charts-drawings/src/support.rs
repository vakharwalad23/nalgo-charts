//! Reaching into the plugin from the tests.

use nalgo_charts_core::Chart;

use super::Drawings;

pub(super) fn held(chart: &Chart) -> &Drawings {
    chart.plugin().unwrap()
}

pub(super) fn edit<R>(chart: &mut Chart, change: impl FnOnce(&mut Drawings) -> R) -> R {
    chart
        .with_plugin(|drawings: &mut Drawings, _| change(drawings))
        .unwrap()
}
