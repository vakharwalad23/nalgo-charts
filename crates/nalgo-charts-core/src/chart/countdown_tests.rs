use super::*;
use crate::bars::Bar;
use crate::chart::Layer;
use crate::paint::{Op, Recorder};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart(period: i64, n: usize, forming: bool) -> Chart {
    let bars = (0..n)
        .map(|i| Bar {
            time: OPEN + i as i64 * period,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 1.0,
        })
        .collect();
    let mut c = Chart::new(
        if period < crate::bars::DAY_MS {
            "1m"
        } else {
            "1d"
        },
        period,
    );
    c.resize(800.0, 500.0);
    c.load(bars, forming);
    c
}

fn texts(r: &Recorder) -> Vec<String> {
    r.ops
        .iter()
        .filter_map(|op| match op {
            Op::Text(t, ..) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_text_rounds_up_and_grows_hours() {
    assert_eq!(time_left(0, false), "00:00");
    assert_eq!(time_left(1, false), "00:01");
    assert_eq!(time_left(59_001, false), "01:00");
    assert_eq!(time_left(3_600_000, false), "1:00:00");
    assert_eq!(time_left(6 * 3_600_000 + 15 * MIN + 1, false), "6:15:01");
}

#[test]
fn a_long_bar_counts_days_and_hours() {
    let week = 7 * 24 * 60 * MIN;
    let mut c = chart(week, 3, true);
    let close = c.bar_close_ms().unwrap();
    for (left, text) in [
        (6 * 86_400_000 + 5 * 3_600_000 + 1, "6d 5h"),
        (86_400_000 - 1, "1d"),
        (86_400_000 - 1_000, "23:59:59"),
    ] {
        c.set_now(Some(close - left));
        assert_eq!(c.countdown_text().as_deref(), Some(text));
    }
}

#[test]
fn a_minute_bar_counts_down_to_its_close() {
    let mut c = chart(MIN, 10, true);
    let last = OPEN + 9 * MIN;
    assert_eq!(c.bar_close_ms(), Some(last + MIN));
    assert!(c.set_now(Some(last + 15_500)));
    assert_eq!(c.countdown_text().as_deref(), Some("00:45"));
    let revision = c.revision();
    assert!(
        !c.set_now(Some(last + 15_900)),
        "the same second shows the same text"
    );
    assert_eq!(c.revision(), revision);
    assert!(c.set_now(Some(last + 16_100)));
    assert!(c.revision() > revision);
    assert!(c.set_now(Some(last + MIN + 1)), "past the close it hides");
    assert_eq!(c.countdown_text(), None);
    assert!(c.set_now(Some(last + 30_000)));
    assert!(c.set_now(None));
    assert_eq!(c.countdown_text(), None);
}

#[test]
fn a_daily_bar_closes_with_its_session_and_a_closed_bar_shows_nothing() {
    let day = 24 * 60 * MIN;
    let mut c = chart(day, 3, true);
    let open = OPEN + 2 * day;
    let close = open + 375 * MIN;
    // Without sessions the day ends at the exchange's midnight
    assert_eq!(c.bar_close_ms(), Some(open - open.rem_euclid(day) + day));
    c.set_sessions(&[(open, close)]);
    assert_eq!(c.bar_close_ms(), Some(close));
    c.set_now(Some(close - 3_600_000 - 1));
    assert_eq!(c.countdown_text().as_deref(), Some("1:00:01"));
    let closed = chart(MIN, 5, false);
    assert_eq!(closed.bar_close_ms(), None);
}

#[test]
fn the_tag_draws_in_the_top_layer_under_the_price_and_honours_the_toggle() {
    let mut c = chart(MIN, 50, true);
    c.set_now(Some(OPEN + 49 * MIN + 20_000));
    let mut live = Recorder::default();
    c.render_layer(&mut live, Layer::Top);
    assert!(texts(&live).contains(&"00:40".to_owned()));
    let mut base = Recorder::default();
    c.render_layer(&mut base, Layer::Base);
    assert!(!texts(&base).contains(&"00:40".to_owned()));
    c.settings.countdown = false;
    let mut full = Recorder::default();
    c.render(&mut full);
    assert!(!texts(&full).contains(&"00:40".to_owned()));
}

#[test]
fn a_bar_under_ten_seconds_counts_down_in_milliseconds() {
    let mut c = chart(1_000, 3, true);
    let last = OPEN + 2_000;
    c.set_now(Some(last + 250));
    assert_eq!(c.countdown_text().as_deref(), Some("00:00.750"));
    assert!(c.set_now(Some(last + 251)));
    let mut c = chart(1, 3, true);
    c.set_now(Some(OPEN + 2));
    assert_eq!(c.countdown_text().as_deref(), Some("00:00.001"));
}

#[test]
fn a_bar_of_trades_has_no_time_left() {
    let mut c = Chart::new("100t", 1_000);
    c.tick(OPEN, 100.0, 1.0);
    c.set_now(Some(OPEN + 1));
    assert_eq!(c.bar_close_ms(), None);
    assert_eq!(c.countdown_text(), None);
}
