use serde_json::Value;

use super::super::{BAR_FIELDS, Flags};
use nalgo_charts::sessions::SessionsChart;

use super::*;
use crate::Spot;

const OPEN: f64 = 1_792_122_300_000.0;
const MIN: f64 = 60_000.0;
const RSI: &str = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");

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

fn out(host: &ChartHost) -> Value {
    serde_json::from_slice(host.out()).unwrap()
}

#[test]
fn indicator_colors_replace_plot_colors_by_plot_and_keep_blanks_as_the_script_has_them() {
    let mut host = host();
    let n = text(&mut host, &format!("rsi\t\t{RSI}"));
    assert!(host.set_indicator(n));
    let n = text(&mut host, "rsi\t#112233,,nonsense");
    assert!(host.set_indicator_colors(n));
    let (_, rsi) = host.chart.indicators().next().unwrap();
    assert_eq!(
        rsi.colors,
        vec![Some(Rgba::rgb(0x11, 0x22, 0x33)), None, None]
    );
    let n = text(&mut host, "rsi");
    assert!(host.set_indicator_colors(n));
    let (_, rsi) = host.chart.indicators().next().unwrap();
    assert!(rsi.colors.is_empty());
    let n = text(&mut host, "none\t#112233");
    assert!(!host.set_indicator_colors(n));
}

#[test]
fn indicators_add_a_pane_report_errors_and_hide_and_go() {
    let mut host = host();
    let n = text(&mut host, &format!("rsi\t{{\"length\":10}}\t{RSI}"));
    assert!(host.set_indicator(n));
    assert!(host.out().is_empty());
    assert_eq!(host.chart.frame().layout.panes.len(), 1);
    let n = text(&mut host, "bad\t\tplot nonsense(");
    assert!(!host.set_indicator(n));
    let error = out(&host);
    assert_eq!(error["error"], "invalid");
    assert!(!error["diagnostics"].as_array().unwrap().is_empty());
    let n = text(&mut host, &format!("rsi2\t[1]\t{RSI}"));
    assert!(!host.set_indicator(n));
    assert_eq!(out(&host)["error"], "inputs_invalid");
    let n = text(&mut host, "rsi");
    assert!(host.set_indicator_visible(n, false));
    let n = text(&mut host, "none");
    assert!(!host.set_indicator_visible(n, false));
    let n = text(&mut host, "rsi");
    assert!(host.remove_indicator(n));
    assert!(host.chart.frame().layout.panes.is_empty());
}

#[test]
fn sessions_bands_and_the_session_open_reach_the_chart() {
    let mut host = host();
    let pairs = host.numbers(6);
    pairs.copy_from_slice(&[OPEN, OPEN + 375.0 * MIN, 5.0, 1.0, f64::NAN, 1.0]);
    host.set_sessions(3);
    host.set_session_open(OPEN);
    host.set_session_open(-1.0);
    let bands = format!(
        "{}\t{}\tPre-open\n{}\t{}\tClosing auction\n",
        OPEN as i64,
        OPEN as i64 + 600_000,
        OPEN as i64 + 3_000_000,
        OPEN as i64 + 3_600_000
    );
    let n = text(&mut host, &bands);
    assert!(host.set_bands(n));
    assert_eq!(host.chart.placed_bands().len(), 2);
    for bad in ["1\t2", "x\t2\tl", "5\t1\tbackwards"] {
        let n = text(&mut host, bad);
        assert!(!host.set_bands(n), "{bad}");
    }
    assert_eq!(host.chart.placed_bands().len(), 2);
    host.set_bands_visible(false);
    assert!(!host.chart.bands_visible());
    host.set_volume(false);
    assert!(!host.chart.settings.volume);
}

#[test]
fn terms_read_decimals_and_refuse_a_bad_tick() {
    let mut host = host();
    let n = text(&mut host, "0.10\t25000\t24000");
    assert!(host.set_terms(n));
    assert_eq!(host.chart.terms().tick_size.to_string(), "0.10");
    assert_eq!(
        host.chart.terms().upper_limit.map(|d| d.to_string()),
        Some("25000".into())
    );
    let n = text(&mut host, "0.05\t\t");
    assert!(host.set_terms(n));
    assert_eq!(host.chart.terms().lower_limit, None);
    for bad in ["0\t\t", "x\t\t", "0.05\t\t\t", "0.05"] {
        let n = text(&mut host, bad);
        assert!(!host.set_terms(n), "{bad}");
    }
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
    assert_eq!(host.chart.settings.click_trade, Some(Side::Sell));
    host.set_click_trade(7);
    assert_eq!(host.chart.settings.click_trade, None);
}

#[test]
fn drawings_round_trip_and_drop_unusable_ones() {
    let mut host = host();
    let t = OPEN as i64 + 10 * 60_000;
    let raw = format!(
        r#"[{{"id":"d1","tool":"segment","points":[{{"timestamp":{t},"value":24600}},
        {{"timestamp":{},"value":24620}}]}},{{"id":"","tool":"segment","points":[]}}]"#,
        t + 600_000
    );
    let n = text(&mut host, &raw);
    assert_eq!(host.set_drawings(n), 1);
    let len = host.drawings();
    assert_eq!(len, host.out().len());
    let back = out(&host);
    assert_eq!(back[0]["id"], "d1");
    assert_eq!(back[0]["tool"], "segment");
    let n = text(&mut host, "not json");
    assert_eq!(host.set_drawings(n), 0);
    assert_eq!(host.chart.drawings().len(), 1);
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
fn selecting_a_drawing_queues_its_id() {
    let mut host = host();
    let t = OPEN as i64 + 40 * 60_000;
    let raw = format!(
        r#"[{{"id":"d1","tool":"horizontalStraightLine","points":[{{"timestamp":{t},"value":24600}}]}}]"#
    );
    let n = text(&mut host, &raw);
    assert_eq!(host.set_drawings(n), 1);
    let y = host.chart.frame().price.y_of(24_600.0);
    let down = host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(2, 1, 0, Spot::untimed(300.0, y));
    assert_ne!(down.0 & Flags::EVENT, 0);
    assert_eq!(
        host.next_event(),
        Some(super::super::events::EventKind::DrawingSelected)
    );
    let fields: Value = serde_json::from_slice(host.event_text()).unwrap();
    assert_eq!(fields["id"], "d1");
}

#[test]
fn zones_come_as_pairs_of_numbers_or_are_refused_whole() {
    let mut host = ChartHost::new();
    let set = |host: &mut ChartHost, numbers: &[f64], shown, exchange| {
        host.numbers(numbers.len()).copy_from_slice(numbers);
        host.set_zones(shown, exchange)
    };
    assert!(set(&mut host, &[0.0, 19_800.0], 1, 0));
    let changes = [0.0, -14_400.0, 1.793_512_8e12, -18_000.0, 0.0, 3_600.0];
    assert!(set(&mut host, &changes, 2, 1));
    // A change of timeframe keeps them
    let kept = host.chart.zones().1.clone();
    assert_eq!(kept.offset_at(0), 3_600);
    let len = text(&mut host, "5m");
    assert!(host.configure(300_000.0, len));
    assert_eq!(host.chart.zones().1, &kept);
    assert!(!set(&mut host, &[5.0, 0.0, 5.0, 60.0, 0.0, 0.0], 2, 0));
    assert!(!set(&mut host, &[0.0, 1e9], 1, 0));
    assert!(!host.set_zones(9_000, 9_000));
}
