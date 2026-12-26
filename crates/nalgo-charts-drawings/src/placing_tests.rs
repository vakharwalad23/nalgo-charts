use super::*;
use crate::support::{edit, held};
use crate::{Drawings, DrawingsChart, ID};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Cursor, Key, Modifiers, PointerKind, SMOOTH_MS};

const MIN: i64 = 60_000;
const MOUSE: PointerType = PointerType::Mouse;
const TOUCH: PointerType = PointerType::Touch;

fn chart(smooth: bool) -> Chart {
    let bars = (0..300)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
            Bar {
                time: i * MIN,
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
    c.load(bars, false);
    // Three times as wide
    for _ in 0..5 {
        c.key(&Key {
            code: "Equal".into(),
            modifiers: Modifiers::default(),
            repeat: false,
        });
    }
    if smooth {
        c.set_smoothing(SMOOTH_MS);
        c.advance(0.0);
    }
    c
}

fn send(c: &mut Chart, kind: PointerKind, device: PointerType, x: f64, y: f64) -> Response {
    c.pointer(Pointer {
        kind,
        id: 1,
        device,
        at: Point::new(x, y),
    })
}

// Presses at `from`, moves in steps of about a pixel to `to`, and holds
fn hold(c: &mut Chart, device: PointerType, from: Point, to: Point) {
    send(c, PointerKind::Down, device, from.x, from.y);
    let steps = from.distance(to).ceil().max(1.0) as u32;
    for k in 1..=steps {
        let t = f64::from(k) / f64::from(steps);
        let x = from.x + (to.x - from.x) * t;
        let y = from.y + (to.y - from.y) * t;
        send(c, PointerKind::Move, device, x, y);
    }
}

fn drag(c: &mut Chart, device: PointerType, from: Point, to: Point) -> Response {
    hold(c, device, from, to);
    send(c, PointerKind::Up, device, to.x, to.y)
}

fn place(c: &mut Chart, tool: DrawingTool, a: Point, b: Point) {
    c.set_tool(Some(tool));
    let r = drag(c, MOUSE, a, b);
    assert!(r.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(c.tool(), None);
}

fn pixels(c: &Chart) -> Vec<Point> {
    held(c).drawing_pixels(c, &c.frame(), &c.drawings()[0])
}

const A: Point = Point { x: 200.0, y: 150.0 };
const B: Point = Point { x: 400.0, y: 260.0 };

#[test]
fn one_drag_places_both_points() {
    for device in [MOUSE, TOUCH] {
        let mut c = chart(true);
        c.set_tool(Some(DrawingTool::Segment));
        hold(&mut c, device, A, B);
        assert_eq!(
            c.crosshair(),
            Some(B),
            "the next point shows under the drag"
        );
        assert!(c.drawings().is_empty());
        send(&mut c, PointerKind::Up, device, B.x, B.y);
        assert_eq!(c.drawings().len(), 1);
        let p = pixels(&c);
        let half = c.view().bar_space() / 2.0 + 1.0;
        assert!((p[0].x - A.x).abs() <= half && (p[0].y - A.y).abs() < 1.0);
        assert!((p[1].x - B.x).abs() <= half && (p[1].y - B.y).abs() < 1.0);
    }
}

#[test]
fn a_shaky_click_still_places_one_point_at_a_time() {
    let mut c = chart(true);
    c.set_tool(Some(DrawingTool::Segment));
    drag(&mut c, MOUSE, A, Point::new(A.x + 2.0, A.y));
    assert!(c.drawings().is_empty());
    assert_eq!(held(&c).draft.as_ref().map(|d| d.points.len()), Some(1));
    drag(&mut c, MOUSE, B, B);
    assert_eq!(c.drawings().len(), 1);
}

#[test]
fn a_moved_drawing_follows_every_pixel_and_settles_on_its_bars() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    c.advance(0.0);
    edit(&mut c, |d| d.drift = None);
    let before = pixels(&c);
    let space = c.view().bar_space();
    assert!(space > 15.0);
    let from = Point::new(300.0, before[0].y + (before[1].y - before[0].y) / 2.0);
    send(&mut c, PointerKind::Down, MOUSE, from.x, from.y);
    send(&mut c, PointerKind::Move, MOUSE, from.x + 3.0, from.y);
    assert_eq!(pixels(&c), before, "nothing jumps when the drag starts");
    for k in 1..=40 {
        let k = f64::from(k);
        send(&mut c, PointerKind::Move, MOUSE, from.x + 3.0 + k, from.y);
        for (now, was) in pixels(&c).iter().zip(&before) {
            assert!((now.x - was.x - k).abs() < 1e-6, "{k}");
            assert_eq!(now.y, was.y);
        }
        // What is stored stays on bars, so other clients read the same drawing
        for p in &c.drawings()[0].points {
            assert_eq!(p.timestamp % MIN, 0);
        }
    }
    let up = send(&mut c, PointerKind::Up, MOUSE, from.x + 43.0, from.y);
    assert_eq!(up.events, vec![ChartEvent::Changed(ID)]);
    let held = pixels(&c)[0].x;
    let bars = ((40.0 / space).round() * space) + before[0].x;
    let (mut now, mut last, mut frames) = (0.0, (held - bars).abs(), 0);
    while c.advance(now).moving {
        now += 1000.0 / 60.0;
        let off = (pixels(&c)[0].x - bars).abs();
        assert!(off <= last + 1e-9);
        last = off;
        frames += 1;
    }
    assert!(frames > 3);
    assert!((pixels(&c)[0].x - bars).abs() < 1e-6);
}

#[test]
fn without_smoothing_a_moved_drawing_goes_from_bar_to_bar() {
    let mut c = chart(false);
    place(&mut c, DrawingTool::Segment, A, B);
    let before = pixels(&c);
    let at = Point::new(300.0, (before[0].y + before[1].y) / 2.0);
    hold(&mut c, MOUSE, at, Point::new(at.x + 9.0, at.y));
    assert_eq!(pixels(&c), before);
    assert_eq!(held(&c).drift, None);
}

#[test]
fn a_rectangle_side_moves_only_that_side_and_a_corner_two() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Rect, A, B);
    edit(&mut c, |d| d.drift = None);
    let was = c.drawings()[0].points.clone();
    let p = pixels(&c);
    let right = Point::new(p[1].x, (p[0].y + p[1].y) / 2.0);
    drag(
        &mut c,
        MOUSE,
        right,
        Point::new(right.x + 60.0, right.y + 40.0),
    );
    let now = c.drawings()[0].points.clone();
    assert_eq!(now[0], was[0]);
    assert_eq!(now[1].value, was[1].value);
    assert!(now[1].timestamp > was[1].timestamp);
    edit(&mut c, |d| d.drift = None);
    let p = pixels(&c);
    drag(
        &mut c,
        MOUSE,
        Point::new(p[1].x, p[0].y),
        Point::new(p[1].x - 40.0, p[0].y - 30.0),
    );
    let corner = c.drawings()[0].points.clone();
    assert_eq!(corner[0].timestamp, now[0].timestamp);
    assert_eq!(corner[1].value, now[1].value);
    assert!(corner[0].value > now[0].value);
    assert!(corner[1].timestamp < now[1].timestamp);
}

#[test]
fn a_finger_takes_the_nearest_handle_from_further_away() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    edit(&mut c, |d| d.drift = None);
    let p = pixels(&c)[1];
    let off = Point::new(p.x + 11.0, p.y + 10.0);
    let f = c.frame();
    assert!(held(&c).drawing_at(&c, &f, off, MOUSE).is_none());
    let (_, handle) = held(&c).drawing_at(&c, &f, off, TOUCH).unwrap();
    assert_eq!(handle.and_then(|h| h.time), Some(1));
}

#[test]
fn a_press_that_only_shakes_changes_no_drawing() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    edit(&mut c, |d| d.drift = None);
    let was = c.drawings().to_vec();
    let p = pixels(&c)[1];
    let r = drag(&mut c, MOUSE, p, Point::new(p.x + 2.0, p.y + 2.0));
    assert!(r.events.is_empty());
    assert_eq!(c.drawings(), was);
}

#[test]
fn a_second_finger_puts_back_what_the_first_was_moving_or_placing() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    edit(&mut c, |d| d.drift = None);
    let was = c.drawings().to_vec();
    let p = pixels(&c)[1];
    hold(&mut c, TOUCH, p, Point::new(p.x + 80.0, p.y));
    assert_ne!(c.drawings(), was);
    let second = |c: &mut Chart, kind| {
        c.pointer(Pointer {
            kind,
            id: 2,
            device: TOUCH,
            at: Point::new(100.0, 100.0),
        })
    };
    second(&mut c, PointerKind::Down);
    assert_eq!(c.drawings(), was);
    second(&mut c, PointerKind::Up);
    send(&mut c, PointerKind::Up, TOUCH, p.x, p.y);
    c.set_tool(Some(DrawingTool::Segment));
    send(&mut c, PointerKind::Down, TOUCH, 200.0, 200.0);
    assert!(held(&c).draft.is_some());
    second(&mut c, PointerKind::Down);
    assert_eq!(held(&c).draft, None);
}

#[test]
fn a_mouse_over_a_drawing_marks_it_once_and_shows_the_move_cursor() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    edit(&mut c, |d| d.selected = None);
    let p = pixels(&c);
    let (x, y) = ((p[0].x + p[1].x) / 2.0, (p[0].y + p[1].y) / 2.0);
    send(&mut c, PointerKind::Move, MOUSE, 500.0, 80.0);
    let plain = c.base_key(&c.frame());
    send(&mut c, PointerKind::Move, MOUSE, x, y);
    assert_eq!(c.cursor(), Cursor::Move);
    assert_eq!(
        held(&c).hovered.as_deref(),
        Some(c.drawings()[0].id.as_str())
    );
    let marked = c.base_key(&c.frame());
    assert_ne!(marked, plain);
    send(&mut c, PointerKind::Move, MOUSE, x + 1.0, y);
    assert_eq!(
        c.base_key(&c.frame()),
        marked,
        "a hover along it draws nothing new"
    );
    send(&mut c, PointerKind::Move, MOUSE, 500.0, 80.0);
    assert_eq!((c.cursor(), &held(&c).hovered), (Cursor::Cross, &None));
}

#[test]
fn a_selected_drawing_tags_its_prices_and_times_on_the_axes() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    let texts = |c: &Chart| {
        let mut r = nalgo_charts_core::paint::Recorder::default();
        c.render_layer(&mut r, nalgo_charts_core::chart::Layer::Top);
        r.ops
            .iter()
            .filter(|o| matches!(o, nalgo_charts_core::paint::Op::Text(..)))
            .count()
    };
    let with = texts(&c);
    edit(&mut c, |d| d.selected = None);
    assert_eq!(with - texts(&c), 4);
}

#[test]
fn escape_ends_a_drag_where_it_is_and_lets_go() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    let was = c.drawings().to_vec();
    let p = pixels(&c)[1];
    hold(&mut c, MOUSE, p, Point::new(p.x + 80.0, p.y));
    let dragged = c.drawings().to_vec();
    assert_ne!(dragged, was);
    c.key(&Key {
        code: "Escape".into(),
        modifiers: Modifiers::default(),
        repeat: false,
    });
    assert_eq!(c.drawings(), dragged);
    assert_eq!(c.selected_drawing(), None);
    send(&mut c, PointerKind::Move, MOUSE, p.x - 50.0, p.y);
    assert_eq!(c.drawings(), dragged, "nothing is held any more");
}

#[test]
fn a_drag_whose_release_never_came_is_taken_back_by_the_next_press() {
    let mut c = chart(true);
    place(&mut c, DrawingTool::Segment, A, B);
    let was = c.drawings().to_vec();
    let p = pixels(&c)[1];
    hold(&mut c, MOUSE, p, Point::new(p.x + 80.0, p.y));
    send(&mut c, PointerKind::Down, MOUSE, 500.0, 60.0);
    assert_eq!(c.drawings(), was);
}
