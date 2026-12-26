use rust_decimal::{Decimal, dec};

use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{PointerKind, PointerType};

use super::*;

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open: mid - 3.0,
                high: mid + 8.0,
                low: mid - 8.0,
                close: mid + 3.0,
                volume: 1_000.0,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Trading::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn line(id: &str, kind: LineKind, price: Decimal) -> TradeLine {
    TradeLine {
        id: id.into(),
        kind,
        price,
        label: "SELL 75".into(),
        tone: LineTone::Sell,
        draggable: true,
        lock_reason: None,
        status: LineStatus::Confirmed,
        buttons: vec![LineButton::Cancel],
        group: Some("b".into()),
    }
}

fn mouse(kind: PointerKind, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    }
}

fn shows(c: &Chart, price: f64) -> bool {
    let s = c.frame().price;
    s.bottom_price() <= price && price <= s.top_price()
}

#[test]
fn a_far_target_widens_the_scale_unless_turned_off() {
    let mut c = chart();
    assert!(!shows(&c, 25_000.0));
    c.set_lines(vec![
        line("e", LineKind::BracketEntry, dec!(24500)),
        line("t", LineKind::BracketTarget, dec!(25000)),
        line("s", LineKind::BracketStop, dec!(24100)),
    ]);
    assert!(shows(&c, 25_000.0));
    assert!(shows(&c, 24_100.0));
    c.set_fit_lines(false);
    assert!(!shows(&c, 25_000.0));
    assert!(!shows(&c, 24_100.0));
}

#[test]
fn lines_widen_log_and_percent_scales() {
    for mode in [ScaleMode::Log, ScaleMode::Percent] {
        let mut c = chart();
        c.settings.scale = mode;
        c.set_lines(vec![line("t", LineKind::Order, dec!(25000))]);
        assert!(shows(&c, 25_000.0), "{mode:?}");
        assert_eq!(c.frame().price.mode, mode);
    }
}

#[test]
fn a_line_at_zero_keeps_the_log_scale() {
    let mut c = chart();
    c.settings.scale = ScaleMode::Log;
    c.set_lines(vec![line("z", LineKind::Order, dec!(0))]);
    assert_eq!(c.frame().price.mode, ScaleMode::Log);
}

#[test]
fn a_hand_set_scale_ignores_the_lines() {
    let mut c = chart();
    let frame = c.frame();
    let x = frame.layout.plot.right() + 10.0;
    let y = frame.layout.plot.y + 100.0;
    c.pointer(mouse(PointerKind::Down, x, y));
    c.pointer(mouse(PointerKind::Move, x, y + 4.0));
    c.pointer(mouse(PointerKind::Up, x, y + 4.0));
    let manual = c.frame().price;
    c.set_lines(vec![line("t", LineKind::Order, dec!(25000))]);
    let after = c.frame().price;
    assert_eq!((after.top, after.bottom), (manual.top, manual.bottom));
}

#[test]
fn the_scale_holds_during_a_drag_and_fits_the_drop() {
    let mut c = chart();
    c.set_lines(vec![line("o", LineKind::Order, dec!(24500))]);
    let before = c.frame().price;
    let y = before.y_of(24_500.0);
    let top = c.frame().layout.plot.y + 2.0;
    c.pointer(mouse(PointerKind::Down, 200.0, y));
    c.pointer(mouse(PointerKind::Move, 200.0, top));
    let during = c.frame().price;
    assert_eq!((during.top, during.bottom), (before.top, before.bottom));
    let events = c.pointer(mouse(PointerKind::Up, 200.0, top)).events;
    let Some(TradingEvent::Dropped(drop)) = events.first().and_then(ChartEvent::of) else {
        panic!("expected a drop, got {events:?}");
    };
    let mut lines = c.lines().lines().to_vec();
    lines[0].price = drop.to;
    c.set_lines(lines);
    let to = drop.to.to_string().parse::<f64>().unwrap_or_default();
    assert!(to > before.top_price() - 5.0);
    assert!(shows(&c, to));
}
