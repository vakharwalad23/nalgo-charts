//! The layers a host keeps apart together show what one pass draws, with every plugin at work.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::AlertsChart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::*;
use nalgo_charts::compare::CompareChart;
use nalgo_charts::drawings::{
    DrawingPoint, DrawingStyle, DrawingTool, DrawingsChart, SavedDrawing,
};
use nalgo_charts::indicators::IndicatorsChart;
use nalgo_charts::paint::{Op, Point, Recorder};
use nalgo_charts::replay::ReplayChart;
use nalgo_charts::sessions::SessionsChart;
use nalgo_charts::volume_profile::VolumeProfileChart;
use rust_decimal::dec;

use nalgo_charts::trading::{
    LineButton, LineKind, LineStatus, LineTone, Side, TradeLine, TradeMark, TradingChart,
};

const MIN: i64 = 60_000;
// The order a layered host composites its layers in
const LAYERED: [Layer; 5] = [
    Layer::Base,
    Layer::Live,
    Layer::Overlay,
    Layer::Top,
    Layer::Pointer,
];
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const TEMPLATES: [&str; 5] = [
    include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl"),
    include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl"),
    include_str!("../../nalgo-charts-indicators/indicators/macd.nsl"),
    include_str!("../../nalgo-charts-indicators/indicators/supertrend.nsl"),
    include_str!("../../nalgo-charts-indicators/indicators/volume.nsl"),
];

fn walk(n: usize) -> Vec<Bar> {
    let mut close = 24_500.0;
    let mut seed: u64 = 99;
    (0..n)
        .map(|i| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let open = close;
            close += ((seed >> 33) % 21) as f64 - 10.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open,
                high: open.max(close) + 3.0,
                low: open.min(close) - 3.0,
                close,
                volume: 500.0 + (seed % 900) as f64,
            }
        })
        .collect()
}

fn busy_chart(n: usize) -> Chart {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 560.0);
    c.load(walk(n), true);
    for (k, text) in TEMPLATES.iter().enumerate() {
        c.set_indicator(&format!("i{k}"), text, "").unwrap();
    }
    c.set_bands(vec![nalgo_charts::sessions::TimeBand {
        from: OPEN + 10 * MIN,
        to: OPEN + 20 * MIN,
        label: "Pre-open".into(),
    }]);
    c.set_trade_marks(vec![TradeMark {
        time: OPEN + (n as i64 - 5) * MIN,
        price: 24_500.0,
        side: Side::Buy,
        label: "Buy long".into(),
    }]);
    c.set_lines(vec![TradeLine {
        id: "o1".into(),
        kind: LineKind::Order,
        price: dec!(24500),
        label: "BUY 75".into(),
        tone: LineTone::Buy,
        draggable: true,
        lock_reason: None,
        status: LineStatus::Confirmed,
        buttons: vec![LineButton::Cancel],
        group: None,
    }]);
    let other: Vec<Bar> = c
        .bars()
        .as_slice()
        .iter()
        .map(|b| Bar {
            close: b.close * 0.4 + 9_000.0,
            ..*b
        })
        .collect();
    assert!(c.set_compare(
        "cmp",
        "OTHERCOIN",
        nalgo_charts::paint::Rgba::rgb(40, 120, 220),
        &other
    ));
    c.set_volume_profile(24);
    assert!(c.set_alert("a1", "Above 24520", dec!(24520), false));
    c.set_now(Some(OPEN + (n as i64 - 1) * MIN + 10_000));
    let t = OPEN + (n as i64 - 30) * MIN;
    c.set_drawings(vec![
        SavedDrawing {
            id: "d1".into(),
            tool: DrawingTool::Segment,
            points: vec![
                DrawingPoint {
                    timestamp: t,
                    value: 24_480.0,
                },
                DrawingPoint {
                    timestamp: t + 20 * MIN,
                    value: 24_520.0,
                },
            ],
            text: None,
            style: DrawingStyle::default(),
            locked: false,
        },
        SavedDrawing {
            id: "d2".into(),
            tool: DrawingTool::LongPosition,
            points: [
                (t, 24_500.0),
                (t + 15 * MIN, 24_530.0),
                (t + 15 * MIN, 24_485.0),
            ]
            .map(|(timestamp, value)| DrawingPoint { timestamp, value })
            .to_vec(),
            text: None,
            style: DrawingStyle::default(),
            locked: false,
        },
        SavedDrawing {
            id: "d3".into(),
            tool: DrawingTool::Brush,
            points: [
                (t + 1_500, 24_470.0),
                (t + 4 * MIN + 700, 24_490.0),
                (t + 9 * MIN, 24_475.0),
            ]
            .map(|(timestamp, value)| DrawingPoint { timestamp, value })
            .to_vec(),
            text: None,
            style: DrawingStyle::default(),
            locked: false,
        },
    ]);
    let mut all = c.drawings().to_vec();
    for (k, tool) in DrawingTool::ALL.into_iter().enumerate() {
        let points = (0..tool.points())
            .map(|i| DrawingPoint {
                timestamp: t + (i * 4 + k) as i64 * MIN,
                value: 24_480.0 + ((i * 17 + k * 5) % 50) as f64,
            })
            .collect();
        all.push(SavedDrawing {
            id: format!("t{k}"),
            tool,
            points,
            text: tool.has_text().then(|| "Note".to_owned()),
            style: DrawingStyle {
                width: Some(2.0),
                ..DrawingStyle::default()
            },
            locked: k % 2 == 0,
        });
    }
    c.set_drawings(all);
    c.pointer(Pointer {
        kind: PointerKind::Move,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(400.0, 200.0),
    });
    c
}

fn drawn(c: &Chart, layers: &[Layer]) -> Vec<String> {
    let mut r = Recorder::default();
    for layer in layers {
        c.render_layer(&mut r, *layer);
    }
    // Clips frame each layer's content, so only what is painted is compared. Band fills split
    // where the layers meet, so fills compare by the area each color covers
    let mut areas: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    let mut ops: Vec<String> = Vec::new();
    for op in &r.ops {
        match op {
            Op::Clip(_) | Op::Unclip => {}
            Op::Fill(points, color) => {
                *areas.entry(format!("{color:?}")).or_default() += covered_area(points);
            }
            // Lines split where the layers meet, so polylines compare segment by segment
            Op::Stroke(points, stroke) if points.len() > 2 => {
                for pair in points.windows(2) {
                    ops.push(format!("{:?}", Op::Stroke(pair.to_vec(), *stroke)));
                }
            }
            other => ops.push(format!("{other:?}")),
        }
    }
    ops.sort();
    ops.extend(areas.into_iter().map(|(c, a)| format!("fill {c} {a:.3}")));
    ops
}

// Area a polygon covers under the even-odd rule. A band whose edges cross (an indicator fill
// where its two lines swap) is not simple, so its signed area would change where it splits
fn covered_area(points: &[Point]) -> f64 {
    let edges: Vec<(Point, Point)> = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .filter(|(a, b)| a.x != b.x)
        .map(|(a, b)| if a.x < b.x { (*a, *b) } else { (*b, *a) })
        .collect();
    let slope = |(a, b): &(Point, Point)| (b.y - a.y) / (b.x - a.x);
    let y_at = |e: &(Point, Point), x: f64| e.0.y + (x - e.0.x) * slope(e);
    let mut xs: Vec<f64> = points.iter().map(|p| p.x).collect();
    for (k, e) in edges.iter().enumerate() {
        for f in &edges[k + 1..] {
            let (lo, hi) = (e.0.x.max(f.0.x), e.1.x.min(f.1.x));
            let ds = slope(e) - slope(f);
            if lo < hi && ds != 0.0 {
                let x = lo + (y_at(f, lo) - y_at(e, lo)) / ds;
                if x > lo && x < hi {
                    xs.push(x);
                }
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.windows(2)
        .filter(|w| w[1] - w[0] > 1e-9)
        .map(|w| {
            let mid = (w[0] + w[1]) / 2.0;
            let mut ys: Vec<f64> = edges
                .iter()
                .filter(|e| e.0.x < mid && mid < e.1.x)
                .map(|e| y_at(e, mid))
                .collect();
            ys.sort_by(f64::total_cmp);
            let covered: f64 = ys.as_chunks::<2>().0.iter().map(|[lo, hi]| hi - lo).sum();
            covered * (w[1] - w[0])
        })
        .sum()
}

fn base_ops(c: &Chart) -> Vec<Op> {
    let mut r = Recorder::default();
    c.render_layer(&mut r, Layer::Base);
    c.render_layer(&mut r, Layer::Overlay);
    r.ops
}

#[test]
fn base_live_and_pointer_paint_exactly_what_a_full_frame_paints() {
    for n in [1, 2, 3, 40, 400] {
        let c = busy_chart(n);
        let full = drawn(&c, &[Layer::Full]);
        assert_eq!(full, drawn(&c, &LAYERED), "{n} bars");
        assert_eq!(full, drawn(&c, &[Layer::Body, Layer::Pointer]), "{n} bars");
    }
}

#[test]
fn layers_paint_a_full_frame_while_replaying() {
    let mut c = busy_chart(400);
    let at = c.bars().get(250).unwrap().time;
    assert!(c.start_replay(at));
    c.replay_step();
    let full = drawn(&c, &[Layer::Full]);
    assert_eq!(full, drawn(&c, &LAYERED));
}

#[test]
fn a_full_frame_is_the_body_then_the_pointer_in_order() {
    let c = busy_chart(200);
    let mut full = Recorder::default();
    c.render(&mut full);
    let mut parts = Recorder::default();
    c.render_layer(&mut parts, Layer::Body);
    c.render_layer(&mut parts, Layer::Pointer);
    assert_eq!(full.ops, parts.ops);
}

#[test]
fn an_equal_base_key_always_means_an_equal_base() {
    let mut c = busy_chart(400);
    let mut t = OPEN + 399 * MIN;
    let mut key = c.base_key(&c.frame());
    let mut base = base_ops(&c);
    let (mut kept, mut changed) = (0, 0);
    for k in 0..600_i64 {
        t += 2_000;
        let price = 24_480.0 + ((k * 37) % 90) as f64;
        c.tick(t, price, 5.0);
        if k % 50 == 7 {
            c.pointer(Pointer {
                kind: PointerKind::Move,
                id: 1,
                device: PointerType::Mouse,
                at: Point::new(100.0 + k as f64, 180.0),
            });
        }
        let now = c.base_key(&c.frame());
        let ops = base_ops(&c);
        if now == key {
            assert_eq!(
                ops, base,
                "base drawn differently under the same key at tick {k}"
            );
            kept += 1;
        } else {
            changed += 1;
        }
        key = now;
        base = ops;
    }
    // Most ticks only move the forming bar, so the kept base must be the common case
    assert!(kept > changed, "kept {kept}, changed {changed}");
    assert!(changed > 0);
}

#[test]
fn view_theme_and_setting_changes_change_the_base_key() {
    let mut c = busy_chart(300);
    let key = |c: &Chart| c.base_key(&c.frame());
    let before = key(&c);
    c.wheel(-120.0, 0.0, Point::new(300.0, 200.0));
    assert_ne!(key(&c), before);
    let before = key(&c);
    c.theme.bg = nalgo_charts::paint::Rgba::rgb(1, 2, 3);
    assert_ne!(key(&c), before);
    let before = key(&c);
    c.settings.volume = !c.settings.volume;
    assert_ne!(key(&c), before);
    let before = key(&c);
    c.pointer(Pointer {
        kind: PointerKind::Move,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(250.0, 220.0),
    });
    assert_eq!(key(&c), before);
}

#[test]
fn the_live_layer_stays_small() {
    let c = busy_chart(400);
    let mut full = Recorder::default();
    c.render(&mut full);
    let mut live = Recorder::default();
    c.render_layer(&mut live, Layer::Live);
    c.render_layer(&mut live, Layer::Top);
    c.render_layer(&mut live, Layer::Pointer);
    assert!(
        live.ops.len() * 10 < full.ops.len(),
        "{} of {}",
        live.ops.len(),
        full.ops.len()
    );
}

#[test]
fn drawings_stack_above_the_forming_bar_and_below_the_trade_lines() {
    let c = busy_chart(400);
    let mut r = Recorder::default();
    for layer in LAYERED {
        c.render_layer(&mut r, layer);
    }
    let mut full = Recorder::default();
    c.render(&mut full);
    // The drawings' ops are the overlay alone; they must sit between the same neighbours
    let mut overlay = Recorder::default();
    c.render_layer(&mut overlay, Layer::Overlay);
    let drawing = overlay
        .ops
        .iter()
        .find(|op| !matches!(op, Op::Clip(_) | Op::Unclip))
        .unwrap()
        .clone();
    let mut live = Recorder::default();
    c.render_layer(&mut live, Layer::Live);
    let forming = live
        .ops
        .iter()
        .find(|op| matches!(op, Op::Rect(..)))
        .unwrap()
        .clone();
    let mut top = Recorder::default();
    c.render_layer(&mut top, Layer::Top);
    let line = top
        .ops
        .iter()
        .find(|op| matches!(op, Op::Stroke(..)))
        .unwrap()
        .clone();
    for ops in [&r.ops, &full.ops] {
        let at = |want: &Op| ops.iter().position(|op| op == want).unwrap();
        assert!(
            at(&forming) < at(&drawing),
            "forming bar under the drawings"
        );
        assert!(
            at(&drawing) < at(&line),
            "last price line over the drawings"
        );
    }
}

#[test]
fn only_solid_lines_split_between_base_and_live() {
    // A dashed line split at the newest bar would restart its pattern there; none may split
    for ty in TYPES {
        let mut c = busy_chart(400);
        c.set_chart_type(ty);
        let mut live = Recorder::default();
        c.render_layer(&mut live, Layer::Live);
        for op in &live.ops {
            if let Op::Stroke(_, stroke) = op {
                assert_eq!(
                    stroke.dash,
                    nalgo_charts::paint::Dash::Solid,
                    "{ty:?} {op:?}"
                );
            }
        }
    }
}

const TYPES: [ChartType; 9] = [
    ChartType::Candles,
    ChartType::HollowCandles,
    ChartType::Bars,
    ChartType::HeikinAshi,
    ChartType::Line,
    ChartType::Area,
    ChartType::Baseline,
    ChartType::StepLine,
    ChartType::Renko,
];

// Everything a look can add, so each part is drawn by the layer it changes with
fn rich_look() -> Look {
    let doc = r##"{
        "borders": true, "text": 13, "watermark": "ACME 50",
        "colors": {"up_border": "#00ff00", "down_border": "#ff0000", "up_wick": "#00aa00"},
        "grid": {"sessions": true, "vertical": false, "style": "dotted"},
        "axis": {"left": true, "inverted": true},
        "unit": {"rate": 0.5, "prefix": "$", "grouping": "thousands"},
        "labels": {"high_low": true, "previous_close": true, "bid_ask": true,
                   "bid_ask_lines": true, "indicator_values": true, "indicator_names": true},
        "legend": {"change": true}
    }"##;
    Look::from_json(&nalgo_charts::json::Json::parse(doc).unwrap()).unwrap()
}

#[test]
fn every_chart_type_paints_the_same_in_layers_after_ticks() {
    for ty in TYPES {
        for n in [1, 2, 3, 40, 400] {
            let mut c = busy_chart(n);
            c.set_chart_type(ty);
            if n % 2 == 0 {
                c.set_look(rich_look());
                c.set_quote(Quote {
                    bid: Some(24_480.0),
                    ask: Some(24_520.0),
                    previous_close: Some(24_400.0),
                });
            }
            let check = |c: &Chart, at: &str| {
                let full = drawn(c, &[Layer::Full]);
                assert_eq!(full, drawn(c, &LAYERED), "{ty:?} {n} bars {at}");
                assert_eq!(
                    full,
                    drawn(c, &[Layer::Body, Layer::Pointer]),
                    "{ty:?} {n} {at}"
                );
            };
            check(&c, "loaded");
            let last = OPEN + (n as i64 - 1) * MIN;
            c.tick(last + 5_000, 24_530.0, 3.0);
            check(&c, "updated");
            c.tick(last + MIN + 1_000, 24_470.0, 3.0);
            check(&c, "opened");
        }
    }
}

#[test]
fn every_chart_type_keeps_an_equal_base_under_an_equal_key() {
    for ty in TYPES {
        let mut c = busy_chart(300);
        c.set_chart_type(ty);
        let mut t = OPEN + 299 * MIN;
        let mut key = c.base_key(&c.frame());
        let mut base = base_ops(&c);
        let mut kept = 0;
        // A brick is far smaller than the swing the other types take, and a new one moves the base
        let swing = if ty == ChartType::Renko { 0.02 } else { 1.0 };
        for k in 0..200_i64 {
            t += 3_000;
            c.tick(t, 24_480.0 + ((k * 37) % 90) as f64 * swing, 5.0);
            let now = c.base_key(&c.frame());
            let ops = base_ops(&c);
            if now == key {
                assert_eq!(ops, base, "{ty:?} base changed under one key at tick {k}");
                kept += 1;
            }
            key = now;
            base = ops;
        }
        assert!(kept > 100, "{ty:?} kept {kept}");
    }
}

#[test]
fn the_chart_type_changes_the_base_key_and_the_fitted_range() {
    let mut c = busy_chart(300);
    let candles = c.frame().price;
    let key = c.base_key(&c.frame());
    c.settings.chart_type = ChartType::Line;
    assert_ne!(c.base_key(&c.frame()), key);
    let line = c.frame().price;
    // Closes never reach the wicks, so a line fits a range no wider than the candles
    assert!(line.top - line.bottom <= candles.top - candles.bottom);
    c.settings.chart_type = ChartType::HeikinAshi;
    let mut r = Recorder::default();
    c.render(&mut r);
    assert!(r.ops.iter().any(|op| matches!(op, Op::Fill(..))));
}
