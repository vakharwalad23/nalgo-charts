//! Patterns report each stage once as their bars close.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts_patterns::{
    Bar, BreakoutOn, Direction, KindSet, Options, PatternKind, Scale, Stage, scan,
};

// Bars along straight legs between (bar, price) waypoints, each 0.4 high to low
fn path(points: &[(u64, f64)], volume: impl Fn(u64) -> f64) -> Vec<Bar> {
    let mut bars = Vec::new();
    for leg in points.windows(2) {
        let ((i0, p0), (i1, p1)) = (leg[0], leg[1]);
        for i in i0..i1 {
            let c = p0 + (p1 - p0) * (i - i0) as f64 / (i1 - i0) as f64;
            bars.push(Bar {
                time: 1_700_000_000_000 + i as i64 * 60_000,
                open: c,
                high: c + 0.2,
                low: c - 0.2,
                close: c,
                volume: volume(i),
            });
        }
    }
    bars
}

fn stages(options: Options, bars: &[Bar]) -> Vec<(Stage, Option<Direction>, u64)> {
    let (_, events) = scan(options, KindSet::one(PatternKind::DoubleTop), bars);
    events
        .iter()
        .map(|e| (e.pattern.stage, e.pattern.direction, e.pattern.id))
        .collect()
}

const TOP: [(u64, f64); 4] = [(0, 100.0), (20, 110.0), (35, 104.0), (50, 110.0)];

fn with(tail: &[(u64, f64)]) -> Vec<Bar> {
    let mut points = TOP.to_vec();
    points.extend_from_slice(tail);
    path(&points, |_| 100.0)
}

#[test]
fn a_double_top_forms_breaks_down_and_reaches_its_target() {
    let bars = with(&[(80, 92.0), (90, 92.0)]);
    let seen = stages(Options::new(Scale::Medium), &bars);
    let kinds: Vec<Stage> = seen.iter().map(|s| s.0).collect();
    assert_eq!(kinds, [Stage::Forming, Stage::Breakout, Stage::Target]);
    assert_eq!(seen[1].1, Some(Direction::Down));
    assert!(
        seen.iter().all(|s| s.2 == seen[0].2),
        "one id for every stage"
    );
    let (_, events) = scan(
        Options::new(Scale::Medium),
        KindSet::one(PatternKind::DoubleTop),
        &bars,
    );
    let broke = &events[1].pattern;
    assert!(broke.breakout.unwrap() < 104.0 && broke.breakout.unwrap() > 103.0);
    assert!(broke.target.unwrap() < broke.breakout.unwrap() - 6.0);
    assert!((1..=10).contains(&broke.quality));
    assert_eq!(broke.pivots.len(), 3);
}

#[test]
fn a_breakout_that_closes_back_inside_fails() {
    let bars = with(&[(62, 102.0), (66, 106.0), (80, 106.0)]);
    let seen: Vec<Stage> = stages(Options::new(Scale::Medium), &bars)
        .iter()
        .map(|s| s.0)
        .collect();
    assert_eq!(seen, [Stage::Forming, Stage::Breakout, Stage::Failed]);
}

#[test]
fn a_close_above_the_tops_invalidates_before_any_breakout() {
    let bars = with(&[(56, 106.0), (66, 116.0), (70, 116.0)]);
    let seen: Vec<Stage> = stages(Options::new(Scale::Medium), &bars)
        .iter()
        .map(|s| s.0)
        .collect();
    assert_eq!(seen, [Stage::Forming, Stage::Invalidated]);
}

#[test]
fn a_wick_through_the_neckline_breaks_out_on_touch_only() {
    let bars = with(&[(60, 103.95), (75, 103.95)]);
    let broke = |on: BreakoutOn| {
        let options = Options {
            breakout_on: on,
            ..Options::new(Scale::Medium)
        };
        stages(options, &bars)
            .iter()
            .any(|s| s.0 == Stage::Breakout)
    };
    assert!(broke(BreakoutOn::Touch));
    assert!(!broke(BreakoutOn::Close));
}

#[test]
fn volume_confirmation_holds_back_a_quiet_breakout() {
    let quiet = path(
        &[TOP.as_slice(), &[(80, 92.0), (90, 92.0)]].concat(),
        |_| 100.0,
    );
    let options = Options {
        volume_confirm: true,
        ..Options::new(Scale::Medium)
    };
    let seen: Vec<Stage> = stages(options, &quiet).iter().map(|s| s.0).collect();
    assert!(!seen.contains(&Stage::Breakout), "{seen:?}");
    let loud = path(&[TOP.as_slice(), &[(80, 92.0), (90, 92.0)]].concat(), |i| {
        if i >= 55 { 300.0 } else { 100.0 }
    });
    let seen: Vec<Stage> = stages(options, &loud).iter().map(|s| s.0).collect();
    assert!(seen.contains(&Stage::Breakout), "{seen:?}");
}

#[test]
fn the_same_bars_give_the_same_patterns() {
    let mut points = vec![(0, 100.0)];
    for k in 0..30u64 {
        let price = 100.0 + ((k * 7) % 11) as f64 * 1.3 - ((k * 3) % 5) as f64;
        points.push(((k + 1) * 9, price));
    }
    let bars = path(&points, |i| 50.0 + (i % 7) as f64);
    let run = || {
        let (_, events) = scan(Options::new(Scale::Small), KindSet::ALL, &bars);
        events
            .into_iter()
            .map(|e| {
                (
                    e.pattern.id,
                    e.pattern.kind,
                    e.pattern.stage,
                    e.pattern.stage_index,
                )
            })
            .collect::<Vec<_>>()
    };
    let first = run();
    assert!(!first.is_empty());
    assert_eq!(first, run());
    let mut stages_of = std::collections::HashMap::new();
    for (id, _, stage, _) in &first {
        let list: &mut Vec<Stage> = stages_of.entry(*id).or_default();
        assert!(!list.contains(stage), "a stage reported twice");
        list.push(*stage);
    }
}

#[test]
fn a_shape_drawn_by_a_few_trades_is_no_pattern() {
    let mut bars = with(&[(80, 92.0), (90, 92.0)]);
    let whole = stages(Options::new(Scale::Medium), &bars);
    assert!(!whole.is_empty());
    // The same turns spread over three times the minutes, two in three without a trade
    let start = bars[0].time;
    for bar in bars.iter_mut().skip(2) {
        bar.time = start + (bar.time - start) * 3;
    }
    assert!(stages(Options::new(Scale::Medium), &bars).is_empty());
}
