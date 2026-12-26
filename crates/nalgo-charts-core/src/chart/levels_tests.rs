use super::*;
use crate::bars::Bar;
use crate::chart::{Look, PRICE_AXIS_WIDTH};
use crate::json::Json;
use crate::paint::{Op, Recorder};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart(labels: &str) -> Chart {
    let mut c = Chart::new("1m", MIN);
    c.resize(900.0, 500.0);
    let bars = (0..60)
        .map(|i| {
            let mid = 100.0 + f64::from(i % 5);
            let (high, low) = match i {
                20 => (mid + 30.0, mid - 1.0),
                50 => (mid + 1.0, mid - 30.0),
                _ => (mid + 1.0, mid - 1.0),
            };
            Bar {
                time: OPEN + i64::from(i) * MIN,
                open: mid,
                high,
                low,
                close: mid,
                volume: 1.0,
            }
        })
        .collect();
    c.load(bars, true);
    let doc = Json::parse(&format!(r#"{{"labels":{labels}}}"#)).unwrap();
    c.set_look(Look::from_json(&doc).unwrap());
    c
}

fn texts(c: &Chart) -> Vec<(String, Point)> {
    let mut r = Recorder::default();
    c.render(&mut r);
    r.ops
        .into_iter()
        .filter_map(|op| match op {
            Op::Text(t, at, _) => Some((t, at)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_highest_and_lowest_bars_carry_their_prices() {
    let c = chart(r#"{"high_low":true}"#);
    let frame = c.frame();
    let found = texts(&c);
    for (i, value) in [(20, 130.0), (50, 70.0)] {
        let y = frame.price.y_of(value);
        let (_, at) = found
            .iter()
            .find(|(t, at)| *t == format!("{value:.2}") && at.y == y && at.x < 836.0)
            .unwrap();
        assert!((at.x - c.x_at(&frame, f64::from(i))).abs() < 30.0);
    }
    let plain = texts(&chart("{}"));
    assert!(!plain.iter().any(|(t, at)| t == "130.00" && at.x < 836.0));
}

#[test]
fn quotes_mark_the_axis_clear_of_the_last_price() {
    let mut c = chart(r#"{"bid_ask":true,"bid_ask_lines":true,"previous_close":true}"#);
    assert!(c.set_quote(Quote {
        bid: Some(103.9),
        ask: Some(104.1),
        previous_close: Some(f64::NAN),
    }));
    assert!(!c.set_quote(Quote {
        bid: Some(103.9),
        ask: Some(104.1),
        previous_close: Some(-1.0),
    }));
    let axis = 900.0 - PRICE_AXIS_WIDTH;
    let row = |text: &str| {
        let found = texts(&c);
        let at = found.iter().find(|(t, at)| t == text && at.x > axis);
        at.unwrap().1.y
    };
    let (bid, ask, last) = (row("103.90"), row("104.10"), row("104.00"));
    assert!((bid - last).abs() >= 17.9 && (ask - last).abs() >= 17.9);
    assert!((bid - ask).abs() >= 17.9);
}

#[test]
fn tags_sit_at_their_price_when_overlap_is_allowed() {
    let mut c = chart(r#"{"bid_ask":true,"avoid_overlap":false}"#);
    c.set_quote(Quote {
        bid: Some(103.9),
        ..Quote::default()
    });
    let y = c.frame().price.y_of(103.9);
    assert!(texts(&c).iter().any(|(t, at)| t == "103.90" && at.y == y));
}

#[test]
fn indicator_values_and_names_stand_by_the_axis() {
    let mut c = chart(r#"{"indicator_values":true,"indicator_names":true}"#);
    let far = "indicator \"Far\"\noverlay\nplot chart.close + 10 \"Far\"";
    c.set_indicator("far", far, "").unwrap();
    let found = texts(&c);
    let axis = 900.0 - PRICE_AXIS_WIDTH;
    let value = found.iter().find(|(t, at)| t == "114.00" && at.x > axis);
    let name = found.iter().find(|(t, at)| t == "Far" && at.x < axis);
    assert_eq!(value.unwrap().1.y, name.unwrap().1.y);
}

#[test]
fn a_taken_row_moves_a_tag_to_the_nearest_free_one() {
    let mut taken = Taken::default();
    taken.add(90.0, 110.0);
    assert_eq!(taken.place(104.0, 9.0, (0.0, 200.0)), 119.0);
    assert_eq!(taken.place(104.0, 9.0, (0.0, 200.0)), 81.0);
    // The next free row either way lies past the tags already moved
    assert_eq!(taken.place(104.0, 9.0, (0.0, 200.0)), 137.0);
    // Without room it stays on its price
    assert_eq!(taken.place(104.0, 9.0, (95.0, 105.0)), 104.0);
}

#[test]
fn ink_reads_on_light_and_dark_tags() {
    assert_eq!(ink_on(Rgba::rgb(255, 230, 120)).r, 0x0b);
    assert_eq!(ink_on(Rgba::rgb(20, 60, 160)).r, 0xff);
}
