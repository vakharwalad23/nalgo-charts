use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Look, SMOOTH_MS};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Op, Point, Recorder};

use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../indicators/rsi-levels.nsl");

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

fn chart(bars: i64) -> Chart {
    let mut c = Chart::new("1m", MIN).with(Indicators::default());
    c.resize(900.0, 500.0);
    c.load((0..bars).map(bar).collect(), true);
    c
}

fn look(json: &str) -> Look {
    Look::from_json(&Json::parse(json).unwrap()).unwrap()
}

fn texts(c: &Chart) -> Vec<(String, Point)> {
    let mut r = Recorder::default();
    c.render(&mut r);
    r.ops
        .into_iter()
        .filter_map(|op| match op {
            Op::Text(t, at, _) => Some((t, at)),
            _ => None,
        })
        .collect()
}

fn rows(c: &Chart) -> Vec<String> {
    let (_, ind) = c.indicators().next().unwrap();
    (0..c.bars().len())
        .map(|i| format!("{:?}", ind.row(i)))
        .collect()
}

#[test]
fn a_chart_without_the_plugin_refuses_every_indicator() {
    let mut c = Chart::new("1m", MIN);
    let refused = c.set_indicator("rsi", RSI, "");
    assert_eq!(refused, Err(IndicatorError::Unavailable));
    assert!(!c.set_indicator_visible("rsi", true) && !c.remove_indicator("rsi"));
    assert_eq!(c.indicators().count(), 0);
}

#[test]
fn missed_bars_run_through_the_indicators() {
    let mut c = chart(200);
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    // The socket dropped at bar 199 and came back in bar 220, which one trade has opened
    c.tick(OPEN + 220 * MIN, 24_600.0, 5.0);
    assert!(c.catch_up((150..221).map(bar).collect(), true));
    let mut loaded = chart(221);
    loaded.set_indicator("ribbon", RIBBON, "").unwrap();
    assert_eq!(rows(&c), rows(&loaded));
}

#[test]
fn indicator_values_and_names_stand_by_the_axis() {
    let mut c = chart(100);
    c.set_look(look(
        r#"{"labels":{"indicator_values":true,"indicator_names":true}}"#,
    ));
    let far = "indicator \"Far\"\noverlay\nplot chart.close + 10 \"Far\"";
    c.set_indicator("far", far, "").unwrap();
    let shown = c.quoted_text(c.bars().last().unwrap().close + 10.0);
    let found = texts(&c);
    let axis = c.layout().axis.x;
    let value = found.iter().find(|(t, at)| *t == shown && at.x > axis);
    let name = found.iter().find(|(t, at)| t == "Far" && at.x < axis);
    assert_eq!(value.unwrap().1.y, name.unwrap().1.y);
}

#[test]
fn a_price_only_fit_ignores_far_overlays() {
    let mut c = chart(100);
    let far = "indicator \"Far\"\noverlay\nplot chart.close * 2 \"Far\"";
    c.set_indicator("far", far, "").unwrap();
    let wide = c.frame().price;
    c.set_look(look(r#"{"axis":{"price_only":true}}"#));
    let tight = c.frame().price;
    assert!(wide.top > 40_000.0 && tight.top < 25_000.0);
}

#[test]
fn a_page_of_history_runs_the_indicators_over_several_frames() {
    let mut c = Chart::new("1m", MIN).with(Indicators::default());
    c.resize(800.0, 500.0);
    c.set_smoothing(SMOOTH_MS);
    let page = |from: i64, n: i64| (from..from + n).map(bar).collect::<Vec<_>>();
    c.load(page(5_000, 900), false);
    c.set_indicator("rsi", RSI, "").unwrap();
    let value = |c: &Chart, bar: usize| c.indicators().next().unwrap().1.plot_value(0, bar);
    let newest = value(&c, 899);
    assert_eq!(c.prepend(page(2_000, 3_000)), 3_000);
    assert_eq!(value(&c, 3_899), newest, "what is on screen stays");
    assert_eq!(value(&c, 2_000), None);
    let mut frames = 0;
    let mut now = 0.0;
    while c.advance(now).moving {
        now += 16.0;
        frames += 1;
    }
    assert_eq!(frames, 9, "a slice of the bars in each frame");
    assert!(value(&c, 2_000).is_some());
    // A table of sessions the chart already has starts nothing
    c.set_sessions(&[]);
    assert!(!c.advance(now + 16.0).moving);
    c.set_sessions(&[(0, 1)]);
    c.set_smoothing(0.0);
    assert!(c.indicators().all(|(_, i)| !i.rebuilding()));
}
