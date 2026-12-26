use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Magnet, PointerKind, PointerType};
use nalgo_charts_core::paint::{Dash, Op, Recorder};

use super::support::held;
use super::*;
use crate::{DrawingTool, Prim};
use nalgo_charts_core::paint::Point;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
            Bar {
                time: OPEN + i * MIN,
                open: mid - 3.0,
                high: mid + 8.0,
                low: mid - 8.0,
                close: mid + 3.0,
                volume: 1_000.0,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Drawings::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn click(c: &mut Chart, x: f64, y: f64) -> Response {
    let mouse = |kind| Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    };
    let r = c.pointer(mouse(PointerKind::Down));
    c.pointer(mouse(PointerKind::Up));
    r
}

fn drag(c: &mut Chart, from: Point, to: Point) {
    for (kind, at) in [
        (PointerKind::Down, from),
        (PointerKind::Move, to),
        (PointerKind::Up, to),
    ] {
        c.pointer(Pointer {
            kind,
            id: 1,
            device: PointerType::Mouse,
            at,
        });
    }
}

#[test]
fn two_presses_place_a_long_position_with_its_stop_mirrored() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::LongPosition));
    assert!(click(&mut c, 300.0, 200.0).events.is_empty());
    let done = click(&mut c, 450.0, 150.0);
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    let points = &c.drawings()[0].points;
    assert_eq!(points.len(), 3);
    let (entry, target, stop) = (points[0], points[1], points[2]);
    assert!(target.value > entry.value);
    assert!((target.value - entry.value - (entry.value - stop.value)).abs() < 1e-6);
    assert_eq!(target.timestamp, stop.timestamp);
    assert!(target.timestamp > entry.timestamp);
}

#[test]
fn a_short_position_puts_its_target_below_the_entry_whichever_way_it_is_drawn() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::ShortPosition));
    click(&mut c, 300.0, 200.0);
    click(&mut c, 450.0, 150.0);
    let points = &c.drawings()[0].points;
    assert!(points[1].value < points[0].value);
    assert!(points[2].value > points[0].value);
}

#[test]
fn dragging_the_stop_handle_moves_only_the_stop() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::LongPosition));
    click(&mut c, 300.0, 200.0);
    click(&mut c, 450.0, 150.0);
    let before = c.drawings()[0].points.clone();
    let price = c.frame().price;
    let stop_y = price.y_of(before[2].value);
    drag(
        &mut c,
        Point::new(450.0, stop_y),
        Point::new(450.0, stop_y + 30.0),
    );
    let after = &c.drawings()[0].points;
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1]);
    assert!(after[2].value < before[2].value);
}

#[test]
fn three_point_tools_take_three_presses() {
    for tool in [
        DrawingTool::FibonacciExtension,
        DrawingTool::AndrewsPitchfork,
    ] {
        let mut c = chart();
        c.set_tool(Some(tool));
        click(&mut c, 200.0, 300.0);
        click(&mut c, 300.0, 150.0);
        assert!(c.drawings().is_empty(), "{tool:?}");
        click(&mut c, 400.0, 250.0);
        assert_eq!(c.drawings().len(), 1, "{tool:?}");
        assert_eq!(c.drawings()[0].points.len(), 3);
    }
}

#[test]
fn an_arrow_takes_two_presses_and_draws_a_head() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Arrow));
    click(&mut c, 200.0, 300.0);
    click(&mut c, 300.0, 150.0);
    assert_eq!(c.drawings()[0].points.len(), 2);
    let pixels = held(&c).drawing_pixels(&c, &c.frame(), &c.drawings()[0]);
    let pieces = held(&c).drawing_pieces(&c, &c.frame(), &c.drawings()[0]);
    let heads = pieces
        .iter()
        .filter(|p| matches!(p, Prim::Line(from, _) if *from == pixels[1]))
        .count();
    assert_eq!(heads, 2);
}

#[test]
fn stored_position_tools_parse_by_their_saved_names() {
    let point = serde_json::json!({"timestamp": OPEN, "value": 24_500.0});
    for (name, tool) in [
        ("longPosition", DrawingTool::LongPosition),
        ("shortPosition", DrawingTool::ShortPosition),
        ("arrow", DrawingTool::Arrow),
        ("fibonacciExtension", DrawingTool::FibonacciExtension),
        ("andrewsPitchfork", DrawingTool::AndrewsPitchfork),
    ] {
        let points = vec![point.clone(); tool.points()];
        let raw = serde_json::json!({"id": "a", "tool": name, "points": points});
        let read = nalgo_charts_core::json::Json::parse(&raw.to_string()).unwrap();
        let parsed = crate::parse_drawing(&read).unwrap();
        assert_eq!(parsed.tool, tool);
        let saved = nalgo_charts_core::json::Json::from(&parsed).to_string();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&saved).unwrap()["points"][0]["value"],
            24_500.0
        );
        assert_eq!(
            crate::parse_drawing(&nalgo_charts_core::json::Json::parse(&saved).unwrap()),
            Some(parsed)
        );
    }
}

// A mouse event at a place
fn mouse(kind: PointerKind, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    }
}

#[test]
fn a_placed_segment_lands_on_the_wicks_and_the_crosshair_follows() {
    let mut c = chart();
    c.settings.magnet = Magnet::Strong;
    let frame = c.frame();
    let x = 400.0;
    let under = usize::try_from(c.bar_at(&frame, x)).unwrap();
    let bar = *c.bars().get(under).unwrap();
    let y = frame.price.y_of(bar.high) - 3.0;
    c.set_tool(Some(DrawingTool::Segment));
    for (px, py) in [(x, y), (x + 100.0, 120.0)] {
        c.pointer(mouse(PointerKind::Down, px, py));
        c.pointer(mouse(PointerKind::Up, px, py));
    }
    let points = &c.drawings()[0].points;
    assert_eq!(points[0].value, bar.high);
    c.pointer(mouse(PointerKind::Move, x, y));
    let mut r = Recorder::default();
    let frame = c.render(&mut r);
    let snapped = frame.price.y_of(bar.high);
    let row = |op: &Op| {
        matches!(op, Op::Stroke(pts, s) if pts.len() == 2
        && pts[0].x == 0.0 && pts[0].y == snapped && pts[1].y == snapped && s.dash == Dash::Dashed)
    };
    assert!(r.ops.iter().any(row), "the crosshair line sits on the high");
}
