use super::*;
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::paint::{Op, Recorder};

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..120)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.2).sin() * 30.0;
            Bar {
                time: OPEN + i * MIN,
                open: mid - 2.0,
                high: mid + 6.0,
                low: mid - 6.0,
                close: mid + if i % 3 == 0 { -4.0 } else { 3.0 },
                volume: 1_000.0 + i as f64,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(VolumeProfile::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn profile_rects(c: &Chart) -> Vec<Rect> {
    let plot = c.layout().plot;
    let mut rec = Recorder::default();
    c.render(&mut rec);
    rec.ops
        .iter()
        .filter_map(|op| match op {
            Op::Rect(r, _)
                if (r.right() - plot.right()).abs() < 1e-6 && r.width < plot.width / 3.0 =>
            {
                Some(*r)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_profile_draws_rows_on_the_right_and_a_poc_line() {
    let mut c = chart();
    let before = profile_rects(&c).len();
    c.set_volume_profile(24);
    let rows = profile_rects(&c);
    assert!(rows.len() >= before + 12, "{} rows", rows.len());
    let plot = c.layout().plot;
    let longest = rows.iter().map(|r| r.width).fold(0.0, f64::max);
    assert!(longest <= plot.width * 0.25 + 1e-6);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    let poc = rec.ops.iter().any(|op| {
        matches!(op, Op::Stroke(points, stroke) if stroke.dash == Dash::Dashed
            && points.len() == 2 && points[0].x == plot.x && points[1].x == plot.right())
    });
    assert!(poc);
}

#[test]
fn rows_clamp_and_zero_hides_the_profile() {
    let mut c = chart();
    c.set_volume_profile(1);
    assert_eq!(c.volume_profile(), MIN_PROFILE_ROWS);
    c.set_volume_profile(5_000);
    assert_eq!(c.volume_profile(), MAX_PROFILE_ROWS);
    c.set_volume_profile(0);
    assert_eq!(c.volume_profile(), 0);
    let base = c.base_key(&c.frame());
    c.set_volume_profile(30);
    assert_ne!(c.base_key(&c.frame()), base);
}

#[test]
fn a_chart_without_the_plugin_shows_no_profile() {
    let mut c = Chart::new("1m", MIN);
    c.set_volume_profile(24);
    assert_eq!(c.volume_profile(), 0);
}
