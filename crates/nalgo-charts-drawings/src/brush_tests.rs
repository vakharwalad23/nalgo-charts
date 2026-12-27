use super::*;
use crate::parse_drawing;
use crate::support::{edit, held};
use crate::{Drawings, DrawingsChart, ID, selected_event};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Pointer, PointerKind, PointerType};
use nalgo_charts_core::paint::Recorder;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| Bar {
            time: OPEN + i * MIN,
            open: 24_500.0,
            high: 24_540.0,
            low: 24_460.0,
            close: 24_510.0,
            volume: 1_000.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Drawings::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn at(c: &mut Chart, kind: PointerKind, x: f64, y: f64) -> Response {
    c.pointer(Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    })
}

fn stroke(c: &mut Chart, path: &[(f64, f64)], end: PointerKind) -> Response {
    let Some((&(x, y), rest)) = path.split_first() else {
        return Response::default();
    };
    at(c, PointerKind::Down, x, y);
    for &(x, y) in rest {
        at(c, PointerKind::Move, x, y);
    }
    let &(x, y) = path.last().unwrap_or(&(x, y));
    at(c, end, x, y)
}

fn wave() -> Vec<(f64, f64)> {
    (0..200)
        .map(|i| {
            let x = 200.0 + i as f64 * 1.7;
            (x, 200.0 + (i as f64 * 0.1).sin() * 60.0)
        })
        .collect()
}

#[test]
fn a_drag_places_one_simplified_brush_off_the_bar_grid() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Brush));
    let done = stroke(&mut c, &wave(), PointerKind::Up);
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(c.tool(), None);
    let [d] = c.drawings() else {
        panic!("one drawing expected");
    };
    assert_eq!(d.tool, DrawingTool::Brush);
    assert!(
        d.points.len() > 4 && d.points.len() < 120,
        "{}",
        d.points.len()
    );
    assert!(d.points.iter().any(|p| (p.timestamp - OPEN) % MIN != 0));
    assert!(d.points.windows(2).all(|w| w[0].timestamp < w[1].timestamp));
    let frame = c.frame();
    let first = held(&c).drawing_pixels(&c, &frame, d)[0];
    assert!((first.x - 200.0).abs() < 0.5 && (first.y - 200.0).abs() < 0.5);
}

#[test]
fn a_click_or_a_cancel_places_nothing() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Brush));
    stroke(&mut c, &[(300.0, 200.0), (301.0, 200.5)], PointerKind::Up);
    assert!(c.drawings().is_empty());
    assert_eq!(c.tool(), Some(DrawingTool::Brush));
    stroke(&mut c, &wave(), PointerKind::Cancel);
    assert!(c.drawings().is_empty());
}

#[test]
fn a_stroke_in_progress_is_drawn() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Brush));
    let mut rec = Recorder::default();
    c.render(&mut rec);
    let before = rec.ops.len();
    at(&mut c, PointerKind::Down, 300.0, 200.0);
    at(&mut c, PointerKind::Move, 340.0, 220.0);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(rec.ops.len() > before);
}

#[test]
fn a_press_on_the_path_selects_it_and_a_drag_moves_it_by_whole_bars() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Brush));
    stroke(
        &mut c,
        &[(200.0, 200.0), (300.0, 200.0), (400.0, 260.0)],
        PointerKind::Up,
    );
    let before = c.drawings()[0].points.clone();
    edit(&mut c, |d| d.selected = None);
    let r = at(&mut c, PointerKind::Down, 250.0, 201.0);
    let id = c.drawings()[0].id.clone();
    assert!(r.events.contains(&selected_event(Some(id))));
    at(&mut c, PointerKind::Move, 290.0, 221.0);
    at(&mut c, PointerKind::Up, 290.0, 221.0);
    let after = &c.drawings()[0].points;
    assert_eq!(after.len(), before.len());
    let shift = after[0].timestamp - before[0].timestamp;
    assert!(shift > 0 && shift % MIN == 0);
    for (a, b) in after.iter().zip(&before) {
        assert_eq!(a.timestamp - b.timestamp, shift);
        assert!(a.value < b.value);
    }
}

#[test]
fn stored_brushes_take_two_to_the_most_points() {
    let point = serde_json::json!({"timestamp": OPEN + 1_234, "value": 24_500.0});
    let raw = |n: usize| {
        let raw = serde_json::json!({"id": "b", "tool": "brush", "points": vec![point.clone(); n]});
        nalgo_charts_core::json::Json::parse(&raw.to_string()).unwrap()
    };
    assert_eq!(parse_drawing(&raw(1)), None);
    assert_eq!(
        parse_drawing(&raw(2)).unwrap().points[0].timestamp,
        OPEN + 1_234
    );
    assert!(parse_drawing(&raw(MAX_BRUSH_POINTS)).is_some());
    assert_eq!(parse_drawing(&raw(MAX_BRUSH_POINTS + 1)), None);
}

#[test]
fn strokes_stop_growing_at_the_cap() {
    let mut stroke = Vec::new();
    for i in 0..(MAX_STROKE_POINTS + 50) {
        extend(&mut stroke, Point::new(i as f64 * 4.0, 0.0));
    }
    assert_eq!(stroke.len(), MAX_STROKE_POINTS);
    assert!(!extend(&mut vec![Point::new(0.0, 0.0)], Point::new(1.0, 1.0)).redraw);
}
