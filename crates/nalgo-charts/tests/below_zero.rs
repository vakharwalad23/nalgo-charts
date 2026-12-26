//! A chart whose prices go to zero and below, with every plugin.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::AlertsChart;
use nalgo_charts::bars::{Bar, TickEffect};
use nalgo_charts::chart::*;
use nalgo_charts::json::Json;
use nalgo_charts::paint::{Op, Recorder};
use nalgo_charts::scale::ScaleMode;
use nalgo_charts::trading::{Side, TradeMark, TradingChart};
use rust_decimal::dec;

const MIN: i64 = 60_000;
const START: i64 = 1_792_108_800_000;

fn bar(i: i64, close: f64) -> Bar {
    Bar {
        time: START + i * MIN,
        open: close + 0.5,
        high: close + 1.0,
        low: close - 1.0,
        close,
        volume: 0.25,
    }
}

// Closes of 10, 9, ... down through zero to -9
fn falling() -> Chart {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 500.0);
    c.load((0..20).map(|i| bar(i, 10.0 - i as f64)).collect(), true);
    c
}

fn with_change() -> Look {
    Look::from_json(&Json::parse(r#"{"legend":{"change":true}}"#).unwrap()).unwrap()
}

fn texts(c: &Chart) -> Vec<String> {
    let mut r = Recorder::default();
    c.render(&mut r);
    r.ops
        .iter()
        .filter_map(|op| match op {
            Op::Text(t, _, _) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn trades_take_a_price_through_zero() {
    let mut c = falling();
    let at = START + 19 * MIN + 1;
    for price in [0.0, -40.32, 3.5] {
        assert_ne!(c.tick(at, price, 0.001), TickEffect::Ignored, "{price}");
    }
    let last = c.bars().last().unwrap();
    assert_eq!((last.high, last.low, last.close), (3.5, -40.32, 3.5));
    assert!(texts(&c).iter().any(|t| t == "3.50"));
}

#[test]
fn a_rise_reads_as_a_rise_from_a_price_below_zero() {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 500.0);
    c.set_look(with_change());
    c.load(vec![bar(0, -10.0), bar(1, -5.0)], true);
    assert!(
        texts(&c).iter().any(|t| t == "+5.00 (+50.00%)"),
        "{:?}",
        texts(&c)
    );
    c.settings.scale = ScaleMode::Percent;
    let scale = c.frame().price;
    assert!((scale.reads.of(-10.0)).abs() < 1e-9);
    assert!((scale.reads.of(-5.0) - 50.0).abs() < 1e-9);
    assert!((scale.reads.price(50.0) + 5.0).abs() < 1e-9);
}

#[test]
fn a_change_from_zero_has_no_percent() {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(900.0, 500.0);
    c.set_look(with_change());
    c.load(vec![bar(0, 0.0), bar(1, 2.0)], true);
    assert!(texts(&c).iter().any(|t| t == "+2.00"));
}

#[test]
fn every_series_quote_and_mark_draws_below_zero() {
    let mut c = falling();
    assert!(c.set_alert("a", "Alert", dec!(-3.25), false));
    assert!(c.set_quote(Quote {
        bid: Some(-9.01),
        ask: Some(-8.99),
        previous_close: Some(0.0),
    }));
    let kept = c.set_trade_marks(vec![TradeMark {
        time: START + 15 * MIN,
        price: -5.0,
        side: Side::Buy,
        label: String::new(),
    }]);
    assert_eq!(kept, 1);
    assert!(texts(&c).iter().any(|t| t.contains("-3.25")));
    for chart_type in [
        ChartType::Candles,
        ChartType::HollowCandles,
        ChartType::Bars,
        ChartType::HeikinAshi,
        ChartType::Line,
        ChartType::Area,
        ChartType::Baseline,
        ChartType::StepLine,
        ChartType::Renko,
    ] {
        c.settings.chart_type = chart_type;
        let mut r = Recorder::default();
        c.render(&mut r);
        assert!(r.ops.len() > 10, "{chart_type:?}");
    }
    c.settings.scale = ScaleMode::Log;
    assert_eq!(c.frame().price.mode, ScaleMode::Linear);
    let unit = Json::parse(r#"{"unit":{"kind":"relative","rate":100,"suffix":"%"}}"#).unwrap();
    c.set_look(Look::from_json(&unit).unwrap());
    assert!(!texts(&c).is_empty());
}
