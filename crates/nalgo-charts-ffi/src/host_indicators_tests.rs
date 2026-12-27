use serde_json::Value;

use super::super::BAR_FIELDS;

use super::*;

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
fn a_text_is_checked_without_showing_it() {
    let mut host = host();
    let n = text(&mut host, &format!("{{\"length\":10}}\t{RSI}"));
    assert!(host.check_indicator(n));
    let found = out(&host);
    assert_eq!(found["diagnostics"].as_array().unwrap().len(), 0);
    assert_eq!(found["summary"]["placement"], "pane");
    assert_eq!(found["summary"]["inputs"][0]["name"], "length");
    let n = text(&mut host, "\tplot nonsense(");
    assert!(host.check_indicator(n));
    let found = out(&host);
    assert!(found["summary"].is_null());
    assert_eq!(found["diagnostics"][0]["severity"], "error");
    let n = text(&mut host, &format!("[1]\t{RSI}"));
    assert!(!host.check_indicator(n));
    assert_eq!(host.chart.indicators().count(), 0);
}

#[test]
fn a_null_handle_answers_neutral_values() {
    let h = std::ptr::null_mut();
    assert_eq!(nalgo_chart_set_indicator(h, 3), 0);
    assert_eq!(nalgo_chart_remove_indicator(h, 3), 0);
    assert_eq!(nalgo_chart_set_indicator_visible(h, 3, 1), 0);
}
