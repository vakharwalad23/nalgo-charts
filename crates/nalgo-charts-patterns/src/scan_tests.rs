use std::cmp::Reverse;

use nalgo_charts_detect::PatternKind;

use super::*;

// Bars along straight legs between (bar, price) waypoints, each 0.4 high to low
fn path(points: &[(i64, f64)]) -> Vec<Bar> {
    let mut bars = Vec::new();
    for leg in points.windows(2) {
        let ((i0, p0), (i1, p1)) = (leg[0], leg[1]);
        for i in i0..i1 {
            let c = p0 + (p1 - p0) * (i - i0) as f64 / (i1 - i0) as f64;
            bars.push(Bar {
                time: 1_700_000_000_000 + i * 60_000,
                open: c,
                high: c + 0.2,
                low: c - 0.2,
                close: c,
                volume: 100.0,
            });
        }
    }
    bars
}

const TOP: [(i64, f64); 6] = [
    (0, 100.0),
    (20, 110.0),
    (35, 104.0),
    (50, 110.0),
    (80, 92.0),
    (90, 92.0),
];

fn scan(scales: &[Scale], bars: &[Bar]) -> PatternScan {
    let mut s = PatternScan::new(scales, false);
    s.run(bars);
    s
}

fn state(s: &PatternScan) -> Vec<(u64, Stage)> {
    s.shown((0, 1_000), 1, 50)
        .iter()
        .map(|p| (p.id, p.stage))
        .collect()
}

#[test]
fn bars_taken_one_by_one_find_what_a_scan_finds() {
    let bars = path(&TOP);
    let whole = scan(&Scale::ALL, &bars);
    let mut steps = PatternScan::new(&Scale::ALL, false);
    for n in 1..=bars.len() {
        assert!(steps.sync(&bars[..n]));
        assert!(!steps.sync(&bars[..n]), "a bar is taken once");
    }
    assert_eq!(steps.taken(), bars.len());
    assert!(!state(&whole).is_empty());
    assert_eq!(state(&steps), state(&whole));
}

#[test]
fn a_double_top_has_the_id_the_alert_watcher_gives_it() {
    let bars = path(&TOP);
    let s = scan(&[Scale::Medium], &bars);
    let top = s
        .shown((0, 1_000), 1, 50)
        .into_iter()
        .find(|p| p.kind == PatternKind::DoubleTop)
        .unwrap()
        .clone();
    assert_eq!(top.stage, Stage::Target);
    let watched: Vec<nalgo_charts_detect::Bar> = bars.iter().map(closed).collect();
    let (_, events) = nalgo_charts_detect::scan(
        Options::new(Scale::Medium),
        KindSet::one(PatternKind::DoubleTop),
        &watched,
    );
    assert_eq!(events.last().unwrap().pattern, top);
    assert_eq!(s.get(top.id), Some(&top));
    assert_eq!(s.get(7), None);
}

#[test]
fn a_shape_seen_at_two_scales_shows_once_at_the_larger() {
    let bars = path(&TOP);
    let tops = |scales: &[Scale]| -> Vec<Scale> {
        scan(scales, &bars)
            .shown((0, 1_000), 1, 50)
            .iter()
            .filter(|p| p.kind == PatternKind::DoubleTop)
            .map(|p| p.scale)
            .collect()
    };
    assert_eq!(tops(&[Scale::Small]), [Scale::Small]);
    assert_eq!(tops(&[Scale::Small, Scale::Medium]), [Scale::Medium]);
}

#[test]
fn quality_range_and_count_limit_what_shows() {
    let s = scan(&Scale::ALL, &path(&TOP));
    assert!(s.shown((0, 1_000), 11, 50).is_empty());
    assert_eq!(s.shown((0, 1_000), 1, 1).len(), 1);
    assert!(
        s.shown((0, 5), 1, 50).iter().all(|p| p.first_index() <= 5),
        "only patterns on screen"
    );
    assert!(scan(&[], &path(&TOP)).shown((0, 1_000), 1, 50).is_empty());
}

#[test]
fn a_formed_pattern_ends_at_its_breakout_and_a_forming_one_at_the_newest_bar() {
    let bars = path(&TOP);
    let forming = scan(&[Scale::Medium], &bars[..60]);
    let p = forming.shown((0, 1_000), 1, 50)[0];
    assert_eq!(p.stage, Stage::Forming);
    assert_eq!(end_index(p, forming.taken()), 59);
    let done = scan(&[Scale::Medium], &bars);
    let p = done.get(p.id).unwrap();
    assert_eq!(end_index(p, done.taken()), p.breakout_index.unwrap());
}

#[test]
fn live_patterns_come_first_then_the_newest() {
    // Tops of growing height one after another, the last one still forming
    let mut points = Vec::new();
    for k in 0..4 {
        let (at, top) = (k * 100, 110.0 + k as f64 * 3.0);
        points.extend([(at, 100.0), (at + 20, top), (at + 35, top - 5.0)]);
        points.extend([(at + 50, top), (at + 80, 92.0)]);
    }
    points.pop();
    points.push((358, 113.0));
    let s = scan(&Scale::ALL, &path(&points));
    let all = s.shown((0, 1_000), 1, 50);
    let order = |p: &&Pattern| {
        (
            !is_live(p.stage),
            Reverse(p.last_index()),
            Reverse(p.quality),
        )
    };
    let keys: Vec<_> = all.iter().map(order).collect();
    assert!(keys.len() > 2 && keys.is_sorted(), "{keys:?}");
    assert!(!keys[0].0 && keys.last().unwrap().0, "{keys:?}");
}
