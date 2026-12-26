use serde_json::Value;

use super::super::{BAR_FIELDS, KeyMods};
use super::*;
use crate::Spot;

const OPEN: f64 = 1_792_122_300_000.0;

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
    let input = host.numbers(100 * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        bar.copy_from_slice(&[
            OPEN + i as f64 * 60_000.0,
            24_600.0,
            24_610.0,
            24_590.0,
            24_600.0,
            1.0,
        ]);
    }
    host.load(100, true);
    host
}

fn text(host: &mut ChartHost, value: &str) -> usize {
    host.text_input(value.len())
        .copy_from_slice(value.as_bytes());
    value.len()
}

fn next(host: &mut ChartHost) -> Option<(EventKind, Value)> {
    let kind = host.next_event()?;
    Some((kind, serde_json::from_slice(host.event_text()).unwrap()))
}

#[test]
fn alerts_are_set_from_text_and_refused_when_unreadable() {
    let mut host = host();
    let n = text(&mut host, "a1\tAbove 24610\t24610.05\t0");
    assert!(host.set_alert(n));
    let alert = &host.chart.alerts()[0];
    assert_eq!(
        (alert.id.as_str(), alert.label.as_str()),
        ("a1", "Above 24610")
    );
    assert_eq!(alert.price.to_string(), "24610.05");
    assert!(!alert.triggered);
    for bad in [
        "a1\tx\t24610",
        "a1\tx\tabc\t0",
        "a1\tx\t24610\t2",
        "a1\tx\t1\t0\textra",
    ] {
        let n = text(&mut host, bad);
        assert!(!host.set_alert(n), "{bad}");
    }
    let n = text(&mut host, "a1");
    assert!(host.remove_alert(n));
    assert!(host.chart.alerts().is_empty());
}

#[test]
fn a_crossing_trade_raises_the_flag_and_queues_a_fired_event() {
    let mut host = host();
    let n = text(&mut host, "a1\t\t24610.05\t0");
    host.set_alert(n);
    assert_eq!(host.next_event(), None);
    let flags = host.tick(OPEN + 99.0 * 60_000.0 + 1_000.0, 24_611.0, 1.0);
    assert_ne!(flags.0 & Flags::EVENT, 0);
    let (kind, fields) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::AlertFired);
    assert_eq!(fields["id"], "a1");
    assert_eq!(fields["price"], "24610.05");
    assert_eq!(host.next_event(), None);
    assert!(host.event_text().is_empty());
    let quiet = host.tick(OPEN + 99.0 * 60_000.0 + 2_000.0, 24_612.0, 1.0);
    assert_eq!(quiet.0 & Flags::EVENT, 0);
}

#[test]
fn a_drag_and_alt_a_queue_alert_events() {
    let mut host = host();
    let n = text(&mut host, "a1\t\t24605\t0");
    host.set_alert(n);
    let y = host.chart.frame().price.y_of(24_605.0);
    host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(1, 1, 0, Spot::untimed(300.0, y + 30.0));
    let up = host.pointer(2, 1, 0, Spot::untimed(300.0, y + 30.0));
    assert_ne!(up.0 & Flags::EVENT, 0);
    let (kind, moved) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::AlertMoved);
    assert_eq!(moved["id"], "a1");
    assert!(moved["price"].as_str().unwrap().parse::<f64>().unwrap() < 24_605.0);
    host.pointer(1, 1, 0, Spot::untimed(300.0, y));
    let n = text(&mut host, "KeyA");
    let flags = host.key(n, KeyMods(1), false);
    assert_ne!(flags.0 & Flags::EVENT, 0);
    let (kind, asked) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::AlertRequested);
    assert!(asked["price"].is_string());
}

#[test]
fn trade_line_presses_and_drops_queue_line_events() {
    let mut host = host();
    let lines = r#"[
        {"id":"o1","kind":"order","price":"24605","label":"BUY 75","tone":"buy",
         "draggable":true,"status":"confirmed","buttons":["cancel"]},
        {"id":"p1","kind":"position","price":"24595","label":"POS","tone":"position",
         "draggable":false,"lock_reason":"exit first","status":"confirmed"}
    ]"#;
    let n = text(&mut host, lines);
    assert!(host.set_lines(n));
    let y = host.chart.frame().price.y_of(24_605.0);
    host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(1, 1, 0, Spot::untimed(300.0, y - 25.0));
    let up = host.pointer(2, 1, 0, Spot::untimed(300.0, y - 25.0));
    assert_ne!(up.0 & Flags::EVENT, 0);
    let (kind, drop) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::LineDropped);
    assert_eq!(
        (drop["id"].as_str(), drop["from"].as_str()),
        (Some("o1"), Some("24605"))
    );
    assert!(drop["followers"].as_array().unwrap().is_empty());
    assert!(drop["problem"].is_null());
    let y = host.chart.frame().price.y_of(24_595.0);
    host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(2, 1, 0, Spot::untimed(300.0, y));
    let (kind, locked) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::LineLocked);
    assert_eq!(locked["reason"], "exit first");
}

#[test]
fn click_trading_queues_a_trade_at_event() {
    let mut host = host();
    host.set_click_trade(1);
    let f = host.chart.frame();
    let y = f.price.y_of(24_600.0);
    host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    let up = host.pointer(2, 1, 0, Spot::untimed(300.0, y));
    assert_ne!(up.0 & Flags::EVENT, 0);
    let (kind, trade) = next(&mut host).unwrap();
    assert_eq!(kind, EventKind::TradeAt);
    assert_eq!(trade["side"], "BUY");
    assert_eq!(trade["order_type"], "LIMIT");
    assert!(trade["price"].is_string());
    host.set_click_trade(0);
    host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(2, 1, 0, Spot::untimed(300.0, y));
    assert_eq!(host.next_event(), None);
}

#[test]
fn the_event_queue_is_bounded() {
    let mut host = host();
    for i in 0..MAX_EVENTS + 10 {
        host.queue(
            EventKind::AlertRequested,
            &Json::object([("price", Json::Number(i as f64))]),
        );
    }
    assert_eq!(host.events.queue.len(), MAX_EVENTS);
    assert_eq!(next(&mut host).unwrap().1["price"], 10);
}
