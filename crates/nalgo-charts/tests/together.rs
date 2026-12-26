//! Plugins that meet on one chart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::{AlertEvent, AlertsChart};
use nalgo_charts::bars::{Bar, TickEffect};
use nalgo_charts::chart::*;
use nalgo_charts::replay::ReplayChart;
use nalgo_charts::trading::InstrumentTerms;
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

fn bar(i: i64) -> Bar {
    let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
    Bar {
        time: OPEN + i * MIN,
        open: mid - 3.0,
        high: mid + 8.0,
        low: mid - 8.0,
        close: mid + 3.0,
        volume: 1_000.0 + i as f64,
    }
}

fn span(from: i64, to: i64) -> Vec<Bar> {
    (from..to).map(bar).collect()
}

fn loaded(bars: Vec<Bar>) -> Chart {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

#[test]
fn replay_stays_on_its_bar_and_shows_the_filled_bars_after_it() {
    let mut c = loaded([span(0, 100), span(120, 200)].concat());
    assert!(c.start_replay(OPEN + 150 * MIN));
    let shown = c.bars().last().unwrap().time;
    assert!(c.catch_up(span(90, 230), true));
    assert_eq!(c.bars().last().unwrap().time, shown);
    assert_eq!(c.replay(), Some((151, 230)));
    assert_eq!(c.bars().as_slice(), span(0, 151));
    assert!(c.stop_replay());
    assert_eq!(c.bars().as_slice(), span(0, 230));
}

#[test]
fn renko_builds_its_bricks_from_the_filled_bars() {
    let mut c = loaded(span(0, 200));
    c.set_chart_type(ChartType::Renko);
    assert!(c.catch_up(span(150, 260), true));
    let mut loaded = loaded(span(0, 260));
    loaded.set_chart_type(ChartType::Renko);
    assert_eq!(c.bars().as_slice(), loaded.bars().as_slice());
}

// Quiet closes around two moves, with a true range of 2 each, so a brick is 2 on whole ticks
fn moves() -> Vec<Bar> {
    let closes = [vec![100.0; 30], vec![104.0, 108.0], vec![108.0; 16]].concat();
    let bar = |(i, close): (i64, f64)| Bar {
        time: OPEN + i * MIN,
        open: close,
        high: close + 1.0,
        low: close - 1.0,
        close,
        volume: 10.0,
    };
    (0..).zip(closes).map(bar).collect()
}

#[test]
fn older_bars_and_replay_work_on_bricks() {
    let mut c = loaded(moves());
    c.set_terms(InstrumentTerms {
        tick_size: dec!(0.05),
        ..InstrumentTerms::default()
    });
    c.set_chart_type(ChartType::Renko);
    let count = c.bars().len();
    let older: Vec<Bar> = (1..=60)
        .map(|i| Bar {
            time: OPEN - i * MIN,
            open: 90.0,
            high: 91.0,
            low: 89.0,
            close: if i % 20 < 10 { 90.0 } else { 100.0 },
            volume: 1.0,
        })
        .collect();
    let added = c.prepend(older);
    assert!(added > 5);
    assert_eq!(c.bars().len(), count + added);
    let time = c.bars().get(3).unwrap().time;
    assert!(c.start_replay(time));
    let at = c.live_bar_time().unwrap();
    assert_eq!(c.tick(at + 1, 109.0, 1.0), TickEffect::Ignored);
    assert_eq!(c.bars().len(), 4);
    c.stop_replay();
    assert_eq!(c.bars().last().unwrap().close, 109.0);
}
