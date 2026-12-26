//! Plugins that meet on one chart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::{AlertEvent, AlertsChart};
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::*;
use rust_decimal::dec;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..60).map(|i| Bar {
        time: OPEN + i * MIN,
        open: 24_490.0,
        high: 24_520.0,
        low: 24_480.0,
        close: 24_500.0,
        volume: 1_000.0,
    });
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(800.0, 500.0);
    c.load(bars.collect(), true);
    c
}

#[test]
fn trades_during_replay_still_fire_alerts() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510), false);
    assert!(c.start_replay(OPEN + 10 * MIN));
    c.tick(OPEN + 59 * MIN + 1, 24_511.0, 1.0);
    assert_eq!(fired(&mut c), 1);
    c.tick(OPEN - MIN, 24_400.0, 1.0);
    assert!(fired(&mut c) == 0);
}

fn fired(c: &mut Chart) -> usize {
    let events = c.take_events();
    let one = |e: &&ChartEvent| matches!(e.of(), Some(AlertEvent::Fired { .. }));
    events.iter().filter(one).count()
}
