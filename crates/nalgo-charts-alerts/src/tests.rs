use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Gesture, Modifiers, PointerKind};
use nalgo_charts_core::paint::{Op, Recorder};
use nalgo_charts_core::trading::InstrumentTerms;
use rust_decimal::dec;

use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars: Vec<Bar> = (0..60)
        .map(|i| Bar {
            time: OPEN + i * MIN,
            open: 24_490.0,
            high: 24_520.0,
            low: 24_480.0,
            close: 24_500.0,
            volume: 1_000.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Alerts::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn press(c: &mut Chart, kind: PointerKind, y: f64) -> Response {
    c.pointer(Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(300.0, y),
    })
}

fn alt_a() -> Key {
    Key {
        code: "KeyA".into(),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
        repeat: false,
    }
}

fn only(r: &Response) -> Option<&AlertEvent> {
    let [event] = r.events.as_slice() else {
        return None;
    };
    event.of()
}

fn fired(c: &mut Chart) -> Vec<String> {
    let events = c.take_events();
    let id = |e: &ChartEvent| match e.of() {
        Some(AlertEvent::Fired { id, .. }) => id.clone(),
        _ => panic!("{e:?}"),
    };
    events.iter().map(id).collect()
}

fn y_of(c: &Chart, price: f64) -> f64 {
    c.frame().price.y_of(price)
}

fn twentieths() -> InstrumentTerms {
    InstrumentTerms {
        tick_size: dec!(0.05),
        ..InstrumentTerms::default()
    }
}

#[test]
fn alerts_are_set_replaced_removed_and_bounded() {
    let mut c = chart();
    assert!(c.set_alert("a", "Above", dec!(24510), false));
    assert!(c.set_alert("a", "Above 2", dec!(24515), false));
    assert_eq!(c.alerts().len(), 1);
    assert_eq!(c.alerts()[0].price, dec!(24515));
    assert!(!c.set_alert("", "x", dec!(1), false));
    assert!(!c.set_alert(&"x".repeat(65), "x", dec!(1), false));
    assert!(c.set_alert("long", &"L".repeat(80), dec!(24500), false));
    assert_eq!(c.alerts()[1].label.chars().count(), 32);
    assert!(c.remove_alert("a"));
    assert!(!c.remove_alert("a"));
    for i in 0..MAX_ALERTS {
        c.set_alert(&format!("n{i}"), "", dec!(24500), false);
    }
    assert_eq!(c.alerts().len(), MAX_ALERTS);
    assert!(!c.set_alert("over", "", dec!(24500), false));
    assert!(c.set_alert("n0", "kept", dec!(24501), false));
    c.clear_alerts();
    assert!(c.alerts().is_empty());
}

#[test]
fn a_trade_crossing_an_alert_fires_it_once() {
    let mut c = chart();
    c.set_alert("up", "", dec!(24510), false);
    c.set_alert("down", "", dec!(24490), false);
    c.set_alert("far", "", dec!(25000), false);
    let at = OPEN + 59 * MIN + 1_000;
    c.tick(at, 24_505.0, 1.0);
    assert!(fired(&mut c).is_empty());
    c.tick(at + 1, 24_510.0, 1.0);
    assert_eq!(fired(&mut c), vec!["up".to_owned()]);
    assert!(c.alerts()[0].triggered);
    // Sitting on the level and moving back across it does not fire a fired alert again
    c.tick(at + 2, 24_480.0, 1.0);
    assert_eq!(fired(&mut c), vec!["down".to_owned()]);
    c.tick(at + 3, 24_520.0, 1.0);
    assert!(fired(&mut c).is_empty());
    assert!(!c.alerts()[2].triggered);
    // Set again, it is armed again
    c.set_alert("up", "", dec!(24510), false);
    c.tick(at + 4, 24_500.0, 1.0);
    assert_eq!(fired(&mut c), vec!["up".to_owned()]);
}

#[test]
fn a_trade_that_opens_a_bar_fires_from_the_last_close() {
    let mut c = chart();
    c.set_alert("gap", "", dec!(24550), false);
    c.tick(OPEN + 60 * MIN, 24_560.0, 1.0);
    assert_eq!(fired(&mut c), vec!["gap".to_owned()]);
}

#[test]
fn an_ignored_trade_fires_nothing() {
    let mut c = chart();
    c.set_alert("up", "", dec!(24510), false);
    c.tick(OPEN - MIN, 24_600.0, 1.0);
    assert!(fired(&mut c).is_empty());
}

#[test]
fn dragging_an_alert_moves_it_to_the_tick_grid_and_rearms_it() {
    let mut c = chart();
    c.set_terms(twentieths());
    c.set_alert("a", "Above", dec!(24510), true);
    let y = y_of(&c, 24_510.0);
    assert!(press(&mut c, PointerKind::Down, y + 2.0).redraw);
    assert!(matches!(c.gesture(), Gesture::Plugin(_)));
    let to = y_of(&c, 24_503.02);
    press(&mut c, PointerKind::Move, to);
    let r = press(&mut c, PointerKind::Up, to);
    let Some(AlertEvent::Moved { id, price }) = only(&r) else {
        panic!("{:?}", r.events);
    };
    assert_eq!(id, "a");
    assert_eq!(price.scale().min(2), price.scale());
    assert_eq!(*price % dec!(0.05), dec!(0));
    assert_eq!(c.alerts()[0].price, *price);
    assert!(!c.alerts()[0].triggered);
}

#[test]
fn a_cancelled_or_still_drag_changes_nothing() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510), false);
    let y = y_of(&c, 24_510.0);
    press(&mut c, PointerKind::Down, y);
    let to = y_of(&c, 24_490.0);
    press(&mut c, PointerKind::Move, to);
    assert!(press(&mut c, PointerKind::Cancel, y).events.is_empty());
    assert_eq!(c.alerts()[0].price, dec!(24510));
    press(&mut c, PointerKind::Down, y);
    assert!(press(&mut c, PointerKind::Up, y).events.is_empty());
    assert_eq!(c.alerts()[0].price, dec!(24510));
}

#[test]
fn a_press_away_from_alerts_pans() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510), false);
    let to = y_of(&c, 24_490.0);
    press(&mut c, PointerKind::Down, to);
    assert!(matches!(c.gesture(), Gesture::Pan { .. }));
}

#[test]
fn removing_the_dragged_alert_ends_the_drag() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510), false);
    let to = y_of(&c, 24_510.0);
    press(&mut c, PointerKind::Down, to);
    assert!(c.remove_alert("a"));
    assert_eq!(*c.gesture(), Gesture::Idle);
}

#[test]
fn alt_a_asks_for_an_alert_at_the_crosshair() {
    let mut c = chart();
    c.set_terms(twentieths());
    assert!(c.key(&alt_a()).events.is_empty());
    let y = y_of(&c, 24_507.01);
    press(&mut c, PointerKind::Move, y);
    let r = c.key(&alt_a());
    let Some(AlertEvent::Requested { price }) = only(&r) else {
        panic!("{:?}", r.events);
    };
    assert_eq!(*price % dec!(0.05), dec!(0));
    assert!((*price - dec!(24507)).abs() < dec!(1));
    c.pointer(Pointer {
        kind: PointerKind::Move,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(790.0, y),
    });
    assert!(c.key(&alt_a()).events.is_empty());
}

#[test]
fn alerts_draw_a_line_a_label_and_an_axis_tag() {
    let mut c = chart();
    c.set_alert("a", "Above 24510", dec!(24510), false);
    let mut r = Recorder::default();
    c.render(&mut r);
    let texts = r.texts();
    assert!(texts.contains(&"Above 24510"));
    assert!(texts.contains(&"24,510.00"));
    c.set_alert("a", "", dec!(30000), false);
    let mut r = Recorder::default();
    c.render(&mut r);
    assert!(!r.texts().contains(&"30000.00"));
}

#[test]
fn a_fired_alert_bumps_the_revision() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510), false);
    let before = c.revision();
    c.tick(OPEN + 59 * MIN + 1, 24_511.0, 1.0);
    assert!(c.revision() > before);
}

#[test]
fn an_alert_tag_steps_off_the_last_price_tag() {
    let mut c = chart();
    let tag_y = |c: &Chart, text: &str| {
        let mut r = Recorder::default();
        let axis = c.render(&mut r).layout.axis;
        r.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text(t, at, _) if t == text && at.x > axis.x => Some(at.y),
                _ => None,
            })
            .next_back()
            .unwrap()
    };
    c.set_alert("near", "", dec!(24501), false);
    let last = tag_y(&c, "24,500.00");
    let alert = tag_y(&c, "24,501.00");
    assert!((alert - last).abs() >= 18.0, "{alert} {last}");
    assert!(alert < last);
    c.set_alert("near", "", dec!(24499), false);
    assert!(tag_y(&c, "24,499.00") > tag_y(&c, "24,500.00") + 17.9);
    c.set_alert("near", "", dec!(24520), false);
    assert!((tag_y(&c, "24,520.00") - y_of(&c, 24_520.0)).abs() < 1.0);
}

#[test]
fn an_alert_shakes_free_like_a_trade_line() {
    let mut c = chart();
    c.set_alert("a", "Above", dec!(24505), false);
    let y = y_of(&c, 24_505.0);
    press(&mut c, PointerKind::Down, y + 3.0);
    press(&mut c, PointerKind::Move, y + 5.0);
    assert!(press(&mut c, PointerKind::Up, y + 5.0).events.is_empty());
    assert_eq!(c.alerts()[0].price, dec!(24505));
}

#[test]
fn an_event_reads_as_names_and_json() {
    let mut c = chart();
    c.set_alert("a", "", dec!(24510.50), false);
    c.tick(OPEN + 59 * MIN + 1, 24_511.0, 1.0);
    let events = c.take_events();
    let [ChartEvent::Plugin(event)] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!((event.plugin(), event.name()), ("alerts", "fired"));
    assert_eq!(event.data().to_string(), r#"{"id":"a","price":"24510.50"}"#);
}

#[test]
fn a_chart_without_the_plugin_takes_no_alert() {
    let mut c = Chart::new("1m", MIN);
    assert!(!c.set_alert("a", "", dec!(1), false) && !c.remove_alert("a"));
    c.clear_alerts();
    assert!(c.alerts().is_empty());
}

#[test]
fn a_press_whose_release_never_came_lets_go_with_the_next_one() {
    let mut c = chart();
    c.set_alert("a", "Above", dec!(24510), false);
    let label_y = |c: &Chart| {
        let mut r = Recorder::default();
        c.render(&mut r);
        r.ops.iter().find_map(|o| match o {
            Op::Text(t, at, _) if t == "Above" => Some(at.y),
            _ => None,
        })
    };
    let from = label_y(&c).unwrap();
    press(&mut c, PointerKind::Down, from);
    press(&mut c, PointerKind::Move, from + 60.0);
    assert!(label_y(&c).unwrap() > from + 50.0);
    press(&mut c, PointerKind::Down, from + 120.0);
    assert!(matches!(c.gesture(), Gesture::Pan(_)));
    assert_eq!(label_y(&c), Some(from));
}
