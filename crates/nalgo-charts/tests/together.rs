//! Plugins that meet on one chart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::{AlertEvent, AlertsChart};
use nalgo_charts::bars::{Bar, TickEffect};
use nalgo_charts::chart::*;
use nalgo_charts::drawings::{DrawingEvent, DrawingTool, DrawingsChart, parse_drawing};
use nalgo_charts::json::Json;
use nalgo_charts::paint::{Op, Point, Recorder, Rgba};
use nalgo_charts::patterns::{PatternEvent, PatternScan, PatternsChart, Scale};
use nalgo_charts::price::InstrumentTerms;
use nalgo_charts::replay::ReplayChart;
use nalgo_charts::trading::{LineKind, LineStatus, LineTone, TradeLine, TradingChart};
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

// Two tops at 110 with a low at 104 between them, still forming on the last bar, and its id
fn double_top() -> (Chart, u64) {
    let legs = [
        (0, 100.0),
        (20, 110.0),
        (35, 104.0),
        (50, 110.0),
        (58, 105.2),
    ];
    let mut bars = Vec::new();
    for leg in legs.windows(2) {
        let ((i0, p0), (i1, p1)) = (leg[0], leg[1]);
        for i in i0..i1 {
            let close = p0 + (p1 - p0) * (i - i0) as f64 / (i1 - i0) as f64;
            bars.push(Bar {
                time: OPEN + i * MIN,
                open: close,
                high: close + 0.2,
                low: close - 0.2,
                close,
                volume: 100.0,
            });
        }
    }
    let mut scan = PatternScan::new(&[Scale::Medium], false);
    scan.run(&bars);
    let id = scan.shown((0, 100), 1, 5)[0].id;
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 500.0);
    c.load(bars, false);
    c.set_patterns(&[Scale::Medium], 1);
    (c, id)
}

#[test]
fn a_copied_pattern_becomes_drawings_that_undo_together() {
    let (mut c, id) = double_top();
    let lines = c.pattern_lines();
    assert!(!c.add_lines(&lines), "nothing selected");
    assert!(c.focus_pattern(id));
    let lines = c.pattern_lines();
    assert!(c.add_lines(&lines));
    assert!(!c.drawings().is_empty());
    assert!(
        c.drawings()
            .iter()
            .all(|d| d.tool == DrawingTool::Segment && d.points.len() == 2)
    );
    let ids: std::collections::BTreeSet<&str> =
        c.drawings().iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids.len(), c.drawings().len());
    assert!(c.undo().redraw);
    assert!(c.drawings().is_empty());
}

#[test]
fn a_pressed_drawing_and_a_pattern_let_go_of_each_other() {
    let (mut c, id) = double_top();
    let level = [(OPEN + 5 * MIN, 101.0), (OPEN + 55 * MIN, 101.0)];
    assert!(c.add_lines(&[level]));
    assert!(c.focus_pattern(id));
    let frame = c.frame();
    let on_line = Point::new(
        c.x_of_time(&frame, OPEN + 10 * MIN),
        frame.price.y_of(101.0),
    );
    let press = |c: &mut Chart, at| {
        let mouse = |kind| Pointer {
            kind,
            id: 1,
            device: PointerType::Mouse,
            at,
        };
        let mut events = c.pointer(mouse(PointerKind::Down)).events;
        events.extend(c.pointer(mouse(PointerKind::Up)).events);
        events
    };
    let drawing = c.drawings()[0].id.clone();
    let selected = |id| ChartEvent::plugin(DrawingEvent::Selected(id));
    assert_eq!(
        press(&mut c, on_line),
        [
            selected(Some(drawing)),
            ChartEvent::plugin(PatternEvent::Selected(None))
        ]
    );
    // Nothing there: the drawing is let go
    assert_eq!(press(&mut c, Point::new(10.0, 480.0)), [selected(None)]);
}

#[test]
fn older_bars_and_replay_scan_again() {
    let (whole, id) = double_top();
    let all = whole.bars().as_slice().to_vec();
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 500.0);
    c.load(all[10..].to_vec(), false);
    c.set_patterns(&[Scale::Medium], 1);
    c.prepend(all[..10].to_vec());
    assert!(c.focus_pattern(id), "counted from the oldest bar");
    let from = c.pattern_lines()[0][0].0;
    assert_eq!(whole.bars().get(20).unwrap().time, from);
    assert!(c.start_replay(OPEN + 30 * MIN));
    assert_eq!(c.take_pattern_change(), Some(None), "not there yet");
    assert!(!c.focus_pattern(id));
    c.stop_replay();
    assert!(c.focus_pattern(id));
}

#[test]
fn bricks_hide_the_patterns_until_time_bars_return() {
    let (mut c, id) = double_top();
    assert!(c.focus_pattern(id));
    assert!(c.set_chart_type(ChartType::Renko));
    assert_eq!(c.selected_pattern(), None);
    assert!(!c.focus_pattern(id));
    assert!(c.set_chart_type(ChartType::Candles));
    assert!(c.focus_pattern(id));
}

#[test]
fn the_newest_vwap_piece_is_painted_under_each_price_line() {
    let ink = Rgba::rgb(0x12, 0xfe, 0x56);
    let mut c = loaded(span(0, 200));
    let time = OPEN + 120 * MIN;
    let saved = format!(
        r##"{{"id":"v","tool":"anchoredVwap","points":[{{"timestamp":{time},"value":24500}}],"style":{{"color":"#12fe56"}}}}"##
    );
    let drawing = Json::parse(&saved).as_ref().and_then(parse_drawing);
    c.set_drawings(vec![drawing.unwrap()]);
    c.set_alert("a", "", dec!(24510), false);
    c.set_lines(vec![TradeLine {
        id: "o".into(),
        kind: LineKind::Order,
        price: dec!(24490),
        label: "o".into(),
        tone: LineTone::Buy,
        draggable: true,
        lock_reason: None,
        status: LineStatus::Confirmed,
        buttons: Vec::new(),
        group: None,
    }]);
    let last = c.bars().last().unwrap().close;
    for layer in [Layer::Top, Layer::Full] {
        let mut painted = Recorder::default();
        let frame = c.render_layer(&mut painted, layer);
        let ops = painted.ops;
        let tail = |op: &Op| matches!(op, Op::Stroke(_, s) if s.color == ink);
        let tail = ops.iter().rposition(tail).expect("the piece");
        for price in [last, 24_510.0, 24_490.0] {
            let y = frame.price.y_of(price);
            let level = |op: &Op| {
                let Op::Stroke(path, _) = op else {
                    return false;
                };
                let flat = path.iter().all(|p| (p.y - y).abs() < 1.0);
                flat && path.iter().any(|p| p.x <= frame.layout.plot.x)
            };
            // The last one at the price, as a grid line may lie there too
            let line = ops.iter().rposition(level).expect("a price line");
            assert!(tail < line, "{layer:?}: over the line at {price}");
        }
    }
}
