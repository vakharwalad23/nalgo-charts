use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::paint::{Op, Recorder};

use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn bar(i: i64) -> Bar {
    Bar {
        time: OPEN + i * MIN,
        open: 100.0,
        high: 102.0,
        low: 99.0,
        close: 101.0,
        volume: 10.0,
    }
}

fn chart() -> Chart {
    let mut c = Chart::new("1m", MIN).with(Sessions::default());
    c.resize(800.0, 500.0);
    c.load((100..200).map(bar).collect(), true);
    c
}

fn band(from: i64, to: i64) -> TimeBand {
    TimeBand {
        from: OPEN + from * MIN,
        to: OPEN + to * MIN,
        label: "Auction".into(),
    }
}

fn labels(c: &Chart) -> usize {
    let mut rec = Recorder::default();
    c.render(&mut rec);
    let named = |o: &&Op| matches!(o, Op::Text(t, _, _) if t == "Auction");
    rec.ops.iter().filter(named).count()
}

#[test]
fn bands_follow_the_bars() {
    let mut c = chart();
    c.set_bands(vec![band(20, 40), band(195, 210)]);
    assert_eq!(c.placed_bands().len(), 1);
    assert_eq!(c.prepend((0..100).map(bar).collect()), 100);
    assert_eq!(c.placed_bands().len(), 2);
    let last = c.placed_bands()[1].last;
    c.tick(OPEN + 215 * MIN, 101.0, 1.0);
    assert_eq!(c.placed_bands()[1].last, OPEN + 199 * MIN);
    assert_ne!(c.placed_bands()[1].last, last);
}

#[test]
fn hidden_bands_draw_nothing_and_the_base_knows() {
    let mut c = chart();
    c.set_bands(vec![band(130, 190)]);
    assert_eq!(labels(&c), 1);
    let base = c.base_key(&c.frame());
    c.set_bands_visible(false);
    assert_eq!(labels(&c), 0);
    assert!(!c.bands_visible());
    assert_ne!(c.base_key(&c.frame()), base);
}

#[test]
fn a_chart_without_the_plugin_shades_nothing() {
    let mut c = Chart::new("1m", MIN);
    c.set_bands(vec![band(0, 5)]);
    assert!(c.placed_bands().is_empty() && !c.bands_visible());
}
