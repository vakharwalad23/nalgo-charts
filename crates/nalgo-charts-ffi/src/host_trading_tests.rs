use std::ptr;

use super::super::BAR_FIELDS;
use super::*;

const OPEN: f64 = 1_792_122_300_000.0;
const MIN: f64 = 60_000.0;

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
    let input = host.numbers(100 * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let mid = 24_600.0 + (i as f64 * 0.4).sin() * 20.0;
        bar.copy_from_slice(&[
            OPEN + i as f64 * MIN,
            mid,
            mid + 5.0,
            mid - 5.0,
            mid + 1.0,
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

#[test]
fn trade_lines_read_the_client_json_and_keep_on_bad_input() {
    let mut host = host();
    let lines = r#"[{"id":"o1","kind":"order","price":"24605","label":"BUY 75","tone":"buy",
        "draggable":true,"status":"confirmed"}]"#;
    let n = text(&mut host, lines);
    assert!(host.set_lines(n));
    assert_eq!(host.chart.lines().lines().len(), 1);
    let n = text(&mut host, "[{\"id\":1}]");
    assert!(!host.set_lines(n));
    assert_eq!(host.chart.lines().lines().len(), 1);
    host.set_follow_exits(false);
    assert!(!host.chart.lines().follow);
}

#[test]
fn click_trading_arms_by_side() {
    let mut host = host();
    host.set_click_trade(2);
    assert_eq!(host.chart.click_trade(), Some(Side::Sell));
    host.set_click_trade(7);
    assert_eq!(host.chart.click_trade(), None);
}

#[test]
fn trade_marks_read_from_json_and_drop_unusable_ones() {
    let mut host = host();
    let t = OPEN as i64 + 10 * 60_000;
    let raw = format!(
        r#"[{{"time":{t},"price":24600,"side":"buy","label":"Buy long"}},
        {{"time":{t},"price":24600,"side":"hold"}},{{"time":{t},"side":"sell"}}]"#
    );
    let n = text(&mut host, &raw);
    assert_eq!(host.set_trade_marks(n), 1);
    assert_eq!(host.chart.trade_marks()[0].label, "Buy long");
    let n = text(&mut host, "not json");
    assert_eq!(host.set_trade_marks(n), 0);
    assert_eq!(host.chart.trade_marks().len(), 1);
    let n = text(&mut host, "[]");
    assert_eq!(host.set_trade_marks(n), 0);
    assert!(host.chart.trade_marks().is_empty());
}

#[test]
fn a_null_handle_answers_neutral_values() {
    let h = ptr::null_mut();
    assert_eq!(nalgo_chart_set_lines(h, 3), 0);
    nalgo_chart_set_follow_exits(h, 1);
    nalgo_chart_set_click_trade(h, 1);
    assert_eq!(nalgo_chart_set_trade_marks(h, 2), 0);
}
