use super::*;
use crate::{Trading, TradingChart};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{ChartType, Layer};
use nalgo_charts_core::paint::{Op, Recorder};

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
    let mut c = Chart::new("1m", MIN).with(Trading::default());
    c.resize(800.0, 500.0);
    c.load(bars, false);
    c
}

fn mark(minute: i64, side: Side, label: &str) -> TradeMark {
    TradeMark {
        time: OPEN + minute * MIN,
        price: 24_505.0,
        side,
        label: label.into(),
    }
}

// Tip and tail rows of each arrow of a color with its middle column, in drawing order
fn arrows(c: &Chart, color: Rgba) -> Vec<(f64, f64, f64)> {
    let mut p = Recorder::default();
    c.render(&mut p);
    p.ops
        .iter()
        .filter_map(|op| match op {
            Op::Fill(points, at) if *at == color && points.len() == 7 => {
                Some((points[0].x, points[0].y, points[3].y))
            }
            _ => None,
        })
        .collect()
}

fn texts(c: &Chart) -> Vec<String> {
    let mut p = Recorder::default();
    c.render(&mut p);
    p.texts().into_iter().map(str::to_owned).collect()
}

#[test]
fn a_buy_points_up_under_its_bar_and_a_sell_down_over_it() {
    let mut c = chart();
    let kept = c.set_trade_marks(vec![
        mark(40, Side::Buy, "Buy long"),
        mark(50, Side::Sell, "Sell long exit"),
    ]);
    assert_eq!(kept, 2);
    let frame = c.frame();
    let (x, tip, tail) = arrows(&c, c.theme.up)[0];
    assert!((x - c.bar_x(&frame, 40)).abs() < 1e-9);
    assert!(tip > frame.price.y_of(24_480.0) && tail > tip);
    let (x, tip, tail) = arrows(&c, c.theme.down)[0];
    assert!((x - c.bar_x(&frame, 50)).abs() < 1e-9);
    assert!(tip < frame.price.y_of(24_520.0) && tail < tip);
    let shown = texts(&c);
    assert!(shown.iter().any(|t| t == "Buy long"));
    assert!(shown.iter().any(|t| t == "Sell long exit"));
}

#[test]
fn a_tick_shows_the_fill_price() {
    let mut c = chart();
    c.set_trade_marks(vec![mark(40, Side::Buy, "")]);
    let frame = c.frame();
    let (x, y) = (c.bar_x(&frame, 40), frame.price.y_of(24_505.0));
    let mut p = Recorder::default();
    c.render(&mut p);
    assert!(p.ops.iter().any(|op| matches!(
        op,
        Op::Stroke(points, _)
            if points == &[Point::new(x - TICK_PX, y), Point::new(x + TICK_PX, y)]
    )));
}

#[test]
fn trades_of_one_bar_stack_outward() {
    let mut c = chart();
    c.set_trade_marks(vec![mark(40, Side::Buy, ""), mark(40, Side::Buy, "")]);
    let shown = arrows(&c, c.theme.up);
    assert_eq!(shown.len(), 2);
    assert!((shown[1].1 - shown[0].2 - GAP_PX).abs() < 1e-9);
}

#[test]
fn crowded_trades_keep_their_arrows_and_drop_their_words() {
    let mut c = chart();
    c.set_trade_marks(vec![
        mark(40, Side::Buy, "Buy one"),
        mark(41, Side::Buy, "Buy two"),
    ]);
    assert_eq!(arrows(&c, c.theme.up).len(), 2);
    let shown = texts(&c);
    assert!(shown.iter().any(|t| t == "Buy one"));
    assert!(!shown.iter().any(|t| t == "Buy two"));
}

#[test]
fn a_mark_sits_on_the_bar_that_holds_its_time() {
    let mut c = chart();
    let mut late = mark(40, Side::Buy, "");
    late.time += MIN - 1;
    c.set_trade_marks(vec![late]);
    let x = c.bar_x(&c.frame(), 40);
    assert!((arrows(&c, c.theme.up)[0].0 - x).abs() < 1e-9);
    c.set_trade_marks(vec![mark(-1, Side::Buy, ""), mark(60, Side::Buy, "")]);
    assert!(arrows(&c, c.theme.up).is_empty());
}

#[test]
fn an_arrow_stays_inside_the_pane() {
    let mut c = chart();
    c.set_trade_marks((0..60).map(|_| mark(40, Side::Buy, "")).collect());
    let plot = c.frame().layout.plot;
    for (_, tip, tail) in arrows(&c, c.theme.up) {
        assert!(tip >= plot.y && tail <= plot.bottom());
    }
}

#[test]
fn an_averaged_candle_keeps_the_arrow_clear_of_its_wick() {
    let mut c = chart();
    c.settings.chart_type = ChartType::HeikinAshi;
    c.set_trade_marks(vec![mark(40, Side::Buy, "")]);
    let (low, _) = c.series_range(40, 40).unwrap();
    assert!(arrows(&c, c.theme.up)[0].1 > c.frame().price.y_of(low));
}

#[test]
fn unusable_marks_are_dropped_and_words_are_cut() {
    let mut c = chart();
    let mut broken = mark(40, Side::Buy, "");
    broken.price = f64::NAN;
    let wordy = mark(40, Side::Buy, &"x".repeat(200));
    assert_eq!(c.set_trade_marks(vec![broken, wordy]), 1);
    assert_eq!(c.trade_marks()[0].label.len(), MAX_LABEL);
    let many = vec![mark(40, Side::Sell, ""); MAX_TRADE_MARKS + 1];
    assert_eq!(c.set_trade_marks(many), MAX_TRADE_MARKS);
}

#[test]
fn marks_redraw_the_overlay_layer() {
    let mut c = chart();
    let before = c.revision();
    c.set_trade_marks(vec![mark(40, Side::Buy, "Buy long")]);
    assert_ne!(c.revision(), before);
    let mut p = Recorder::default();
    c.render_layer(&mut p, Layer::Overlay);
    assert!(p.texts().contains(&"Buy long"));
}
