use rust_decimal::dec;

use super::*;
use crate::bars::Bar;
use crate::chart::{Cursor, PointerKind};
use crate::trading::{LineKind, LineStatus, LineTone, TradeLine};

const MIN: i64 = 60_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| Bar {
            time: i * MIN,
            open: 24_490.0,
            high: 24_530.0,
            low: 24_470.0,
            close: 24_510.0,
            volume: 1.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN);
    c.resize(800.0, 500.0);
    c.load(bars, false);
    c.set_lines(vec![TradeLine {
        id: "o".into(),
        kind: LineKind::Order,
        price: dec!(24500),
        label: "BUY 75".into(),
        tone: LineTone::Buy,
        draggable: true,
        lock_reason: None,
        status: LineStatus::Confirmed,
        buttons: Vec::new(),
        group: None,
    }]);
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

fn row(c: &Chart) -> f64 {
    let line = &c.lines().lines()[0];
    c.frame().price.y_of(c.lines().shown_price(line))
}

#[test]
fn a_press_that_only_shakes_never_moves_an_order() {
    for (device, shake) in [(PointerType::Mouse, 2.0), (PointerType::Touch, 4.0)] {
        let mut c = chart();
        let y = row(&c);
        send(&mut c, PointerKind::Down, device, 200.0, y + 2.0);
        send(&mut c, PointerKind::Move, device, 200.0, y + 2.0 + shake);
        assert_eq!(row(&c), y);
        let up = send(&mut c, PointerKind::Up, device, 200.0, y + 2.0 + shake);
        assert!(up.events.is_empty());
        assert_eq!(c.lines().lines()[0].status, LineStatus::Confirmed);
    }
}

#[test]
fn an_order_line_follows_from_where_it_was_taken() {
    let mut c = chart();
    let y = row(&c);
    send(
        &mut c,
        PointerKind::Down,
        PointerType::Mouse,
        200.0,
        y + 4.0,
    );
    send(
        &mut c,
        PointerKind::Move,
        PointerType::Mouse,
        200.0,
        y + 7.0,
    );
    assert_eq!(row(&c), y, "no jump to the pointer");
    for k in 1..=30 {
        let k = f64::from(k);
        send(
            &mut c,
            PointerKind::Move,
            PointerType::Mouse,
            200.0,
            y + 7.0 + k,
        );
        assert!((row(&c) - y - k).abs() < 1e-6);
    }
    let up = send(&mut c, PointerKind::Up, PointerType::Mouse, 200.0, y + 37.0);
    assert!(matches!(up.events.as_slice(), [ChartEvent::LineDropped(_)]));
}

#[test]
fn a_sideways_drag_on_a_line_pans_unless_it_holds_the_label() {
    let mut c = chart();
    let (y, home) = (row(&c), *c.view());
    send(&mut c, PointerKind::Down, PointerType::Touch, 200.0, y);
    send(
        &mut c,
        PointerKind::Move,
        PointerType::Touch,
        240.0,
        y + 3.0,
    );
    assert!(matches!(c.gesture, Gesture::Pan(_)));
    assert_ne!(*c.view(), home);
    let up = send(&mut c, PointerKind::Up, PointerType::Touch, 240.0, y + 3.0);
    assert!(up.events.is_empty());
    assert_eq!(row(&c), y);
    let label = c.layout().plot.right() - 20.0;
    send(&mut c, PointerKind::Down, PointerType::Touch, label, y);
    send(
        &mut c,
        PointerKind::Move,
        PointerType::Touch,
        label - 20.0,
        y + 5.0,
    );
    assert!(matches!(c.gesture, Gesture::Line(_)));
}

#[test]
fn an_alert_shakes_free_the_same_way() {
    let mut c = chart();
    c.set_lines(Vec::new());
    assert!(c.set_alert("a", "Above", dec!(24505), false));
    let y = c.frame().price.y_of(24_505.0);
    send(
        &mut c,
        PointerKind::Down,
        PointerType::Mouse,
        300.0,
        y + 3.0,
    );
    send(
        &mut c,
        PointerKind::Move,
        PointerType::Mouse,
        300.0,
        y + 5.0,
    );
    let up = send(&mut c, PointerKind::Up, PointerType::Mouse, 300.0, y + 5.0);
    assert!(up.events.is_empty());
    assert_eq!(c.alerts()[0].price, dec!(24505));
}

#[test]
fn the_cursor_tells_what_a_press_would_take() {
    let mut c = chart();
    let y = row(&c);
    let mouse = PointerType::Mouse;
    let mut over = |x: f64, y: f64| {
        send(&mut c, PointerKind::Move, mouse, x, y);
        c.cursor()
    };
    assert_eq!(over(200.0, y + 40.0), Cursor::Cross);
    assert_eq!(over(200.0, y + 1.0), Cursor::Rows);
    assert_eq!(over(770.0, 100.0), Cursor::Rows);
    assert_eq!(over(200.0, 490.0), Cursor::Cross);
    send(&mut c, PointerKind::Down, mouse, 200.0, y + 60.0);
    assert_eq!(c.cursor(), Cursor::Cross);
    send(&mut c, PointerKind::Move, mouse, 230.0, y + 60.0);
    assert_eq!(c.cursor(), Cursor::Grabbing);
    send(&mut c, PointerKind::Up, mouse, 230.0, y + 60.0);
    assert_eq!(c.cursor(), Cursor::Cross);
    send(&mut c, PointerKind::Move, mouse, 230.0, y + 1.0);
    send(&mut c, PointerKind::Leave, mouse, 0.0, 0.0);
    assert_eq!(c.cursor(), Cursor::Cross);
}
