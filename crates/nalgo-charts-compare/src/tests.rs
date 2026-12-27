use nalgo_charts_core::paint::{Op, Recorder};
use nalgo_charts_core::scale::ScaleMode;

use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const BLUE: Rgba = Rgba::rgb(40, 120, 220);

fn bar(i: i64, close: f64) -> Bar {
    Bar {
        time: OPEN + i * MIN,
        open: close,
        high: close + 1.0,
        low: close - 1.0,
        close,
        volume: 1.0,
    }
}

fn chart(n: i64) -> Chart {
    let mut c = Chart::new("1m", MIN).with(Compares::default());
    c.resize(800.0, 500.0);
    c.load((0..n).map(|i| bar(i, 24_500.0 + i as f64)).collect(), false);
    c
}

#[test]
fn alignment_carries_the_last_close_and_starts_at_the_first_bar() {
    let mut c = chart(10);
    let other = [bar(2, 100.0), bar(3, 110.0), bar(7, 90.0)];
    assert!(c.set_compare("bank", "OTHERCOIN", BLUE, &other));
    let series = c.compares()[0].clone();
    let aligned = compare_aligned(&c, &series, 0, 9);
    let expected = [
        None,
        None,
        Some(100.0),
        Some(110.0),
        Some(110.0),
        Some(110.0),
        Some(110.0),
    ];
    assert_eq!(&aligned[..7], &expected);
    assert_eq!(aligned[7..], [Some(90.0); 3]);
    assert_eq!(compare_aligned(&c, &series, 4, 5), vec![Some(110.0); 2]);
}

#[test]
fn the_line_starts_at_the_main_close_and_keeps_ratios() {
    let mut c = chart(10);
    let other: Vec<Bar> = (0..10)
        .map(|i| bar(i, 200.0 * (1.0 + i as f64 / 100.0)))
        .collect();
    c.set_compare("x", "X", BLUE, &other);
    let series = c.compares()[0].clone();
    let line = compare_line(&c, &series, (2, 9));
    assert_eq!(line[0], (2, 24_502.0));
    let ratio = other[9].close / other[2].close;
    assert!((line.last().unwrap().1 - 24_502.0 * ratio).abs() < 1e-6);
    assert_eq!(line.len(), 8);
}

#[test]
fn the_price_scale_widens_to_fit_a_compare() {
    let mut c = chart(50);
    let before = c.frame().price;
    let other: Vec<Bar> = (0..50).map(|i| bar(i, 100.0 + i as f64 * 2.0)).collect();
    c.set_compare("x", "X", BLUE, &other);
    let after = c.frame().price;
    assert!(after.top > before.top);
    let series = c.compares()[0].clone();
    let visible = c.frame().visible.unwrap();
    let top = compare_line(&c, &series, visible)
        .iter()
        .map(|p| p.1)
        .fold(f64::MIN, f64::max);
    assert!(after.top >= top);
}

#[test]
fn a_percent_scale_reads_the_compare_change() {
    let mut c = chart(20);
    c.settings.scale = ScaleMode::Percent;
    let other: Vec<Bar> = (0..20)
        .map(|i| bar(i, if i < 19 { 100.0 } else { 110.0 }))
        .collect();
    c.set_compare("x", "X", BLUE, &other);
    let frame = c.frame();
    let visible = frame.visible.unwrap();
    let series = c.compares()[0].clone();
    let line = compare_line(&c, &series, visible);
    let first = c.bars().get(visible.0).unwrap().close;
    let (_, last) = *line.last().unwrap();
    assert!((last / first - 1.1).abs() < 1e-9);
}

#[test]
fn limits_refuse_a_fifth_series_and_series_without_closes() {
    let mut c = chart(10);
    let other = [bar(0, 100.0)];
    for k in 0..MAX_COMPARES {
        assert!(c.set_compare(&format!("c{k}"), "C", BLUE, &other));
    }
    assert!(!c.set_compare("extra", "E", BLUE, &other));
    assert!(c.set_compare("c0", "Renamed", BLUE, &other));
    assert_eq!(c.compares().len(), MAX_COMPARES);
    assert_eq!(c.compares()[0].label, "Renamed");
    assert!(c.remove_compare("c1"));
    assert!(!c.remove_compare("c1"));
    assert!(!c.set_compare("bad", "B", BLUE, &[bar(0, f64::NAN)]));
    assert!(!c.set_compare("", "B", BLUE, &other));
    assert!(!c.set_compare(&"x".repeat(65), "B", BLUE, &other));
    assert!(c.set_compare("long", &"L".repeat(50), BLUE, &other));
    assert_eq!(c.compares().last().unwrap().label.len(), 32);
}

#[test]
fn repeated_times_keep_the_later_bar() {
    let mut c = chart(10);
    c.set_compare("x", "X", BLUE, &[bar(3, 1.0), bar(1, 2.0), bar(3, 5.0)]);
    assert_eq!(
        c.compares()[0].points(),
        &[(OPEN + MIN, 2.0), (OPEN + 3 * MIN, 5.0)]
    );
}

#[test]
fn ticks_update_the_close_and_open_bars_on_the_grid() {
    let mut c = chart(10);
    c.set_compare("x", "X", BLUE, &[bar(9, 100.0)]);
    let revision = c.revision();
    assert!(c.compare_tick("x", OPEN + 9 * MIN + 30_000, 101.0));
    assert!(c.revision() > revision);
    assert!(c.compare_tick("x", OPEN + 11 * MIN + 5_000, 102.0));
    assert_eq!(
        c.compares()[0].points(),
        &[(OPEN + 9 * MIN, 101.0), (OPEN + 11 * MIN, 102.0)]
    );
    assert!(!c.compare_tick("x", OPEN, 99.0));
    assert!(!c.compare_tick("x", OPEN + 12 * MIN, f64::NAN));
    assert!(!c.compare_tick("nope", OPEN + 12 * MIN, 99.0));
}

#[test]
fn a_compare_draws_its_line_and_legend() {
    let mut c = chart(60);
    let other: Vec<Bar> = (0..60).map(|i| bar(i, 300.0 + i as f64)).collect();
    c.set_compare("x", "SECOND", BLUE, &other);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    let line = rec.ops.iter().any(
        |op| matches!(op, Op::Stroke(points, stroke) if stroke.color == BLUE && points.len() > 2),
    );
    assert!(line);
    let texts = rec.texts();
    assert!(
        texts.iter().any(|t| t.starts_with("SECOND 359.00 +")),
        "{texts:?}"
    );
}

#[test]
fn a_compare_moves_with_its_percent_on_either_side_of_zero() {
    let color = Rgba::rgb(1, 2, 3);
    for (main, other) in [(10.0, -10.0), (-10.0, 10.0), (-10.0, -10.0), (10.0, 10.0)] {
        let mut c = Chart::new("1m", MIN).with(Compares::default());
        c.resize(900.0, 500.0);
        c.load(vec![bar(0, main), bar(1, main)], true);
        let up = f64::abs(other) * 0.2;
        assert!(c.set_compare("o", "Other", color, &[bar(0, other), bar(1, other + up)]));
        let series = c.compares()[0].clone();
        let line = compare_line(&c, &series, (0, 1));
        assert!(
            (line[1].1 - (main + f64::abs(main) * 0.2)).abs() < 1e-9,
            "{line:?}"
        );
    }
    let mut c = Chart::new("1m", MIN).with(Compares::default());
    c.load(vec![bar(0, 10.0), bar(1, 9.0)], true);
    assert!(c.set_compare("o", "Other", color, &[bar(0, 0.0), bar(1, 1.0)]));
    let series = c.compares()[0].clone();
    assert!(compare_line(&c, &series, (0, 1)).is_empty());
}

#[test]
fn a_chart_without_the_plugin_takes_no_compare() {
    let mut c = Chart::new("1m", MIN);
    c.load(vec![bar(0, 1.0)], false);
    assert!(!c.set_compare("x", "X", BLUE, &[bar(0, 1.0)]));
    assert!(!c.compare_tick("x", OPEN, 1.0) && !c.remove_compare("x"));
    assert!(c.compares().is_empty());
}
