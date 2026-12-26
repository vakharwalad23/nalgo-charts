//! A chart with every plugin, used the way a host uses it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::bars::{Bar, TickEffect};
use nalgo_charts::chart::*;
use nalgo_charts::drawings::{DrawingTool, DrawingsChart};
use nalgo_charts::indicators::IndicatorsChart;
use nalgo_charts::sessions::SessionsChart;
use rust_decimal::dec;

use nalgo_charts::paint::{Baseline, Op, Painter, Point, Recorder, Rect};
use nalgo_charts::price::InstrumentTerms;
use nalgo_charts::scale::ScaleMode;
use nalgo_charts::trading::{
    LineButton, LineKind, LineStatus, LineTone, OrderType, Side, TradeLine, TradingChart,
    TradingEvent,
};

const LEGEND_ROW: f64 = 16.0;
const TEXT: f64 = 11.0;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");

fn bars(n: usize) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open: mid - 3.0,
                high: mid + 8.0,
                low: mid - 8.0,
                close: mid + 3.0,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect()
}

fn chart() -> Chart {
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(800.0, 500.0);
    c.load(bars(300), true);
    c
}

fn mouse(kind: PointerKind, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    }
}

fn touch(kind: PointerKind, id: i64, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id,
        device: PointerType::Touch,
        at: Point::new(x, y),
    }
}

fn drag(c: &mut Chart, from: (f64, f64), to: (f64, f64)) -> Vec<ChartEvent> {
    let mut events = c.pointer(mouse(PointerKind::Down, from.0, from.1)).events;
    events.extend(c.pointer(mouse(PointerKind::Move, to.0, to.1)).events);
    events.extend(c.pointer(mouse(PointerKind::Up, to.0, to.1)).events);
    events
}

fn alt_r() -> Key {
    Key {
        code: "KeyR".into(),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
        repeat: false,
    }
}

#[test]
fn a_loaded_chart_opens_fitted_and_renders_every_part() {
    let mut c = chart();
    c.set_bands(vec![nalgo_charts::sessions::TimeBand {
        from: OPEN + 240 * MIN,
        to: OPEN + 260 * MIN,
        label: "Closing auction".into(),
    }]);
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    c.set_indicator("rsi", RSI, "").unwrap();
    assert!(c.view().at_home());
    let mut rec = Recorder::default();
    let frame = c.render(&mut rec);
    assert_eq!(frame.layout.panes.len(), 1);
    assert!(frame.layout.plot.height > frame.layout.panes[0].1.height);
    let texts = rec.texts();
    assert!(texts.contains(&"Closing auction"));
    // Band labels sit at the foot of the price pane, clear of the legend rows at its top
    let label_y = rec.ops.iter().find_map(|o| match o {
        Op::Text(t, at, _) if t == "Closing auction" => Some(at.y),
        _ => None,
    });
    assert_eq!(label_y, Some(frame.layout.plot.bottom() - 4.0));
    assert!(texts.contains(&"O") && texts.contains(&"V"));
    assert!(texts.iter().any(|t| t.starts_with("RSI ")));
    assert!(texts.iter().any(|t| t.contains(':')));
    let body = c.theme.up;
    assert!(!rec.rects_of(body).is_empty());
    let clips = rec.ops.iter().filter(|o| matches!(o, Op::Clip(_))).count();
    let unclips = rec.ops.iter().filter(|o| matches!(o, Op::Unclip)).count();
    assert_eq!(clips, unclips);
}

#[test]
fn hidden_indicators_never_stretch_the_price_scale() {
    let mut c = chart();
    c.set_indicator(
        "far",
        "indicator \"Far\"\noverlay\nplot chart.close * 2 \"Far\"",
        "",
    )
    .unwrap();
    let wide = c.frame().price;
    assert!(c.set_indicator_visible("far", false));
    let tight = c.frame().price;
    assert!(wide.top > tight.top * 1.5);
}

#[test]
fn drag_pans_and_alt_r_resets() {
    let mut c = chart();
    let before = c.frame().visible;
    drag(&mut c, (300.0, 200.0), (500.0, 210.0));
    assert_ne!(c.frame().visible, before);
    assert!(!c.view().at_home());
    c.key(&alt_r());
    assert!(c.view().at_home());
    assert_eq!(c.frame().visible, before);
    let mut repeat = alt_r();
    repeat.repeat = true;
    assert!(!c.key(&repeat).redraw);
}

#[test]
fn panning_to_the_oldest_bars_asks_for_history_once() {
    let mut c = chart();
    let events = drag(&mut c, (100.0, 200.0), (700.0, 200.0));
    let first = drag(&mut c, (100.0, 200.0), (700.0, 200.0));
    let asked = events
        .iter()
        .chain(&first)
        .filter(|e| **e == ChartEvent::NeedHistory)
        .count();
    assert_eq!(asked, 1);
    let older: Vec<Bar> = bars(50)
        .into_iter()
        .map(|mut b| {
            b.time -= 50 * MIN;
            b
        })
        .collect();
    assert_eq!(c.prepend(older), 50);
    let again = drag(&mut c, (100.0, 200.0), (700.0, 200.0));
    assert!(again.contains(&ChartEvent::NeedHistory));
}

#[test]
fn wheel_zooms_and_pinch_zooms() {
    let mut c = chart();
    let space = c.view().bar_space();
    c.wheel(0.0, -200.0, Point::new(400.0, 200.0));
    assert!(c.view().bar_space() > space);
    let zoomed = c.view().bar_space();
    c.pointer(touch(PointerKind::Down, 1, 300.0, 200.0));
    c.pointer(touch(PointerKind::Down, 2, 400.0, 200.0));
    c.pointer(touch(PointerKind::Move, 2, 500.0, 200.0));
    assert!((c.view().bar_space() - zoomed * 2.0).abs() < 1e-6);
    c.pointer(touch(PointerKind::Up, 2, 500.0, 200.0));
    c.pointer(touch(PointerKind::Up, 1, 300.0, 200.0));
    assert_eq!(*c.gesture(), Gesture::Idle);
}

#[test]
fn the_price_axis_stretches_the_scale_until_reset() {
    let mut c = chart();
    let fitted = c.frame().price;
    let x = c.layout().axis.x + 10.0;
    drag(&mut c, (x, 200.0), (x, 260.0));
    let stretched = c.frame().price;
    assert!(stretched.top - stretched.bottom > fitted.top - fitted.bottom);
    c.key(&alt_r());
    assert_eq!(c.frame().price, fitted);
}

#[test]
fn scale_modes_change_the_mapping_labels_and_base() {
    let mut c = chart();
    let linear = c.frame();
    let linear_key = c.base_key(&linear);
    c.settings.scale = ScaleMode::Percent;
    let pct = c.frame();
    assert_eq!(pct.price.mode, ScaleMode::Percent);
    let first = linear
        .visible
        .and_then(|(from, _)| c.bars().get(from))
        .map(|b| b.close);
    assert_eq!(Some(pct.price.base), first);
    // A percent scale draws candles where a linear one does and only relabels the axis
    assert_eq!(pct.price.y_of(24_510.0), linear.price.y_of(24_510.0));
    assert_ne!(c.base_key(&pct), linear_key);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(rec.texts().iter().any(|t| t.ends_with('%')));
    c.settings.scale = ScaleMode::Log;
    let log = c.frame();
    assert_eq!(log.price.mode, ScaleMode::Log);
    let (lo, hi) = (log.price.bottom_price(), log.price.top_price());
    assert!(lo < 24_460.0 && hi > 24_540.0);
    assert!((log.price.value_at(log.price.y_of(24_512.5)) - 24_512.5).abs() < 1e-6);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(!rec.texts().iter().any(|t| t.ends_with('%')));
    // A scale stretched by hand holds until the mode maps prices differently
    c.settings.scale = ScaleMode::Linear;
    let x = c.layout().axis.x + 10.0;
    drag(&mut c, (x, 200.0), (x, 260.0));
    let stretched = c.frame().price;
    c.settings.scale = ScaleMode::Percent;
    assert_eq!(c.frame().price.top, stretched.top);
    c.settings.scale = ScaleMode::Log;
    assert_eq!(c.frame().price.mode, ScaleMode::Log);
    assert_ne!(c.frame().price.top, stretched.top);
}

fn order(id: &str, price: rust_decimal::Decimal, kind: LineKind, group: Option<&str>) -> TradeLine {
    TradeLine {
        id: id.into(),
        kind,
        price,
        label: "BUY 75".into(),
        tone: LineTone::Buy,
        draggable: true,
        lock_reason: None,
        status: LineStatus::Confirmed,
        buttons: vec![LineButton::Cancel],
        group: group.map(str::to_owned),
    }
}

#[test]
fn dragging_an_order_line_drops_it_on_the_tick_with_its_exits() {
    let mut c = chart();
    c.set_terms(InstrumentTerms {
        tick_size: dec!(0.05),
        ..InstrumentTerms::default()
    });
    c.set_follow_exits(true);
    c.set_lines(vec![
        order("e", dec!(24500), LineKind::BracketEntry, Some("b")),
        order("s", dec!(24480), LineKind::BracketStop, Some("b")),
    ]);
    let price = c.frame().price;
    let y = price.y_of(24_500.0);
    let to = price.y_of(24_510.02);
    // A mouse drag counts from 3 pixels past the press
    let events = drag(&mut c, (200.0, y), (200.0, to - 3.0));
    let Some(TradingEvent::Dropped(drop)) = events.first().and_then(ChartEvent::of) else {
        panic!("expected a drop, got {events:?}");
    };
    assert_eq!(drop.to.to_string(), "24510.00");
    assert_eq!(drop.followers, vec![("s".into(), dec!(24490.00))]);
    assert_eq!(c.lines().lines()[0].status, LineStatus::Sending);
}

#[test]
fn line_buttons_and_locked_lines_raise_events() {
    let mut c = chart();
    let mut locked = order("p", dec!(24450), LineKind::Position, None);
    locked.draggable = false;
    locked.lock_reason = Some("Exit the position instead".into());
    c.set_lines(vec![order("o", dec!(24500), LineKind::Order, None), locked]);
    let frame = c.frame();
    let y = frame.price.y_of(24_500.0);
    let line = &c.lines().lines()[0];
    let (_, buttons) = nalgo_charts::trading::button_rects(
        line,
        &c.locale().words,
        frame.layout.plot.right() - 4.0,
        y,
    );
    let b = buttons[0].1;
    let r = c.pointer(mouse(PointerKind::Down, b.x + 2.0, b.y + 2.0));
    assert_eq!(
        r.events,
        vec![ChartEvent::plugin(TradingEvent::Button {
            id: "o".into(),
            button: LineButton::Cancel
        })]
    );
    c.pointer(mouse(PointerKind::Up, b.x + 2.0, b.y + 2.0));
    let y = frame.price.y_of(24_450.0);
    let r = c.pointer(mouse(PointerKind::Down, 100.0, y));
    assert_eq!(
        r.events,
        vec![ChartEvent::plugin(TradingEvent::Locked {
            id: "p".into(),
            reason: Some("Exit the position instead".into())
        })]
    );
}

#[test]
fn click_trading_asks_for_a_trade_at_the_snapped_price() {
    let mut c = chart();
    c.set_click_trade(Some(Side::Buy));
    let ltp = c.bars().last().unwrap().close;
    let y = c.frame().price.y_of(ltp - 20.013);
    c.pointer(mouse(PointerKind::Down, 300.0, y));
    let r = c.pointer(mouse(PointerKind::Up, 300.0, y));
    let Some(TradingEvent::TradeAt {
        side,
        price,
        order_type,
    }) = r.events.first().and_then(ChartEvent::of)
    else {
        panic!("expected a trade, got {:?}", r.events);
    };
    assert_eq!(*side, Side::Buy);
    assert_eq!(price.scale(), 2);
    assert_eq!(*order_type, OrderType::Limit);
    c.set_click_trade(Some(Side::Sell));
    c.pointer(mouse(PointerKind::Down, 300.0, y));
    let r = c.pointer(mouse(PointerKind::Up, 300.0, y));
    assert!(matches!(
        r.events.first().and_then(ChartEvent::of),
        Some(TradingEvent::TradeAt {
            order_type: OrderType::StopLimit,
            ..
        })
    ));
    let moved = drag(&mut c, (300.0, y), (360.0, y));
    assert!(moved.is_empty(), "{moved:?}");
}

#[test]
fn drawings_are_placed_moved_and_deleted() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Segment));
    let first = c.pointer(mouse(PointerKind::Down, 200.0, 200.0));
    assert!(first.events.is_empty());
    c.pointer(mouse(PointerKind::Up, 200.0, 200.0));
    let done = c.pointer(mouse(PointerKind::Down, 400.0, 150.0));
    c.pointer(mouse(PointerKind::Up, 400.0, 150.0));
    assert!(done.events.contains(&ChartEvent::Changed("drawings")));
    assert_eq!(c.drawings().len(), 1);
    assert_eq!(c.tool(), None);
    let id = c.drawings()[0].id.clone();
    assert_eq!(c.selected_drawing(), Some(id.as_str()));
    let before = c.drawings()[0].points.clone();
    let moved = drag(&mut c, (300.0, 175.0), (330.0, 195.0));
    assert!(moved.contains(&ChartEvent::Changed("drawings")));
    let after = &c.drawings()[0].points;
    assert_eq!(
        after[0].timestamp - before[0].timestamp,
        after[1].timestamp - before[1].timestamp
    );
    assert!(after[0].timestamp > before[0].timestamp);
    let delete = Key {
        code: "Delete".into(),
        modifiers: Modifiers::default(),
        repeat: false,
    };
    let r = c.key(&delete);
    assert!(r.events.contains(&ChartEvent::Changed("drawings")));
    assert!(c.drawings().is_empty());
    let saved = nalgo_charts::drawings::drawings_json(c.drawings());
    assert_eq!(saved.to_string(), "[]");
}

#[test]
fn ticks_build_bars_and_keep_indicators_current() {
    let mut c = chart();
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    let last = c.bars().last().unwrap().time;
    assert_eq!(c.tick(last + 10_000, 24_600.0, 5.0), TickEffect::Updated);
    assert_eq!(c.tick(last + MIN + 1, 24_601.0, 5.0), TickEffect::Opened);
    let n = c.bars().len();
    let (_, ind) = c.indicators().next().unwrap();
    assert!(ind.row(n - 1).is_some());
    assert!(c.view().at_home());
    assert_eq!(c.ltp(), Some(dec!(24601.00)));
}

#[test]
fn hover_shows_the_crosshair_and_touch_does_not() {
    let mut c = chart();
    c.pointer(mouse(PointerKind::Move, 300.0, 200.0));
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(rec.texts().iter().any(|t| t.starts_with("Fri 16 Oct")));
    c.pointer(mouse(PointerKind::Leave, 300.0, 200.0));
    c.pointer(touch(PointerKind::Move, 3, 300.0, 200.0));
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(!rec.texts().iter().any(|t| t.starts_with("Fri 16 Oct")));
}

#[test]
fn a_narrow_chart_wraps_the_legend_clear_of_the_price_axis() {
    let mut c = chart();
    c.resize(300.0, 500.0);
    let mut rec = Recorder::default();
    let frame = c.render(&mut rec);
    let plot = frame.layout.plot.width;
    let rows: Vec<(String, Point)> = rec
        .ops
        .iter()
        .filter_map(|o| match o {
            // The bar's values sit above everything else at the left
            Op::Text(t, at, _) if at.y < 40.0 && at.x < plot => Some((t.clone(), *at)),
            _ => None,
        })
        .collect();
    let height = |name: &str| rows.iter().find(|(t, _)| t == name).map(|(_, at)| at.y);
    assert!(height("O") < height("V"), "{rows:?}");
    for (text, at) in &rows {
        assert!(
            at.x + rec.measure_text(text, 11.0) <= plot,
            "{text} runs past {plot}"
        );
    }
}

#[test]
fn a_narrow_chart_wraps_indicator_values_clear_of_the_price_axis() {
    const MACD: &str = include_str!("../../nalgo-charts-indicators/indicators/macd.nsl");
    let mut c = chart();
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    c.set_indicator("macd", MACD, "").unwrap();
    c.resize(260.0, 700.0);
    let mut rec = Recorder::default();
    let frame = c.render(&mut rec);
    let right = frame.layout.plot.right();
    let mut wrapped = 0;
    let mut first = std::collections::BTreeMap::new();
    for op in &rec.ops {
        let Op::Text(text, at, style) = op else {
            continue;
        };
        if style.baseline != Baseline::Top || at.x >= right {
            continue;
        }
        assert!(
            at.x + rec.measure_text(text, 11.0) <= right,
            "{text} at {} runs past {right}",
            at.x
        );
        let ink = text.split(' ').next().unwrap_or_default().to_owned();
        wrapped += usize::from(at.x == 8.0 && first.insert(ink, at.y).is_none());
    }
    assert!(wrapped > 4, "values start on {wrapped} rows only");
}

#[test]
fn band_labels_never_overprint_on_narrow_bands() {
    let mut c = chart();
    let band = |from: i64, to: i64| nalgo_charts::sessions::TimeBand {
        from: OPEN + from * MIN,
        to: OPEN + to * MIN,
        label: "Closing auction".into(),
    };
    // Two three-bar bands are far narrower than their label; the wide one has room
    c.set_bands(vec![band(240, 242), band(244, 246), band(250, 290)]);
    let mut rec = Recorder::default();
    c.render(&mut rec);
    let labels = rec
        .ops
        .iter()
        .filter(|o| matches!(o, Op::Text(t, _, _) if t == "Closing auction"))
        .count();
    assert_eq!(labels, 1, "only the wide band has room for its label");
}

#[test]
fn price_labels_stay_clear_of_the_last_price_tag() {
    let mut c = chart();
    let mut overlaps = 0;
    for height in (300..700).step_by(7) {
        c.resize(800.0, f64::from(height));
        let mut rec = Recorder::default();
        let frame = c.render(&mut rec);
        let x = frame.layout.axis.x + 6.0;
        let plot = frame.layout.plot.bottom();
        let bg = c.theme.bg;
        let inks = [c.theme.up, c.theme.down].map(nalgo_charts::chart::ink_on);
        let Some(tag) = rec.ops.iter().find_map(|o| match o {
            Op::Text(_, at, style) if at.x == x && at.y <= plot && inks.contains(&style.color) => {
                Some(at.y)
            }
            _ => None,
        }) else {
            continue;
        };
        for (i, op) in rec.ops.iter().enumerate() {
            let Op::Text(text, at, style) = op else {
                continue;
            };
            let near = (at.y - tag).abs() < 9.0 + TEXT / 2.0;
            if at.x != x || inks.contains(&style.color) || at.y > plot || !near || at.y == tag {
                continue;
            }
            overlaps += 1;
            let blanked = rec.ops[i..].iter().any(|o| {
                matches!(o, Op::Rect(r, color) if *color == bg
                    && r.x > frame.layout.axis.x
                    && r.y <= at.y - TEXT / 2.0
                    && r.bottom() >= at.y + TEXT / 2.0)
            });
            assert!(blanked, "{text} at {} shows under the tag at {tag}", at.y);
        }
    }
    assert!(overlaps > 0, "no height put a label under the tag");
}

#[test]
fn a_short_chart_keeps_each_legend_row_inside_its_pane() {
    let mut c = chart();
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    c.set_indicator("rsi", RSI, "").unwrap();
    c.resize(360.0, 110.0);
    let mut rec = Recorder::default();
    let frame = c.render(&mut rec);
    let plot = frame.layout.plot;
    let panes: Vec<Rect> = frame.layout.panes.iter().map(|(_, r)| *r).collect();
    for op in &rec.ops {
        let Op::Text(text, at, style) = op else {
            continue;
        };
        if at.x != 8.0 || style.baseline != Baseline::Top {
            continue;
        }
        let inside = |r: &Rect| at.y >= r.y && at.y + LEGEND_ROW <= r.bottom() + 0.5;
        assert!(
            inside(&plot) || panes.iter().any(inside),
            "{text} at {} spills out of its pane",
            at.y
        );
    }
}

#[test]
fn an_indicator_added_later_reads_the_sessions_already_set() {
    // A session starting at 06:30 UTC restarts the session average there
    let noon = OPEN + 165 * MIN;
    let sessions = [
        (noon - 86_400_000, noon - 86_100_000),
        (noon, noon + 210 * MIN),
    ];
    let vwap = include_str!("../../nalgo-charts-indicators/indicators/vwap.nsl");
    let rows = |c: &Chart| -> Vec<Option<u64>> {
        let (_, ind) = c.indicators().next().unwrap();
        (0..c.bars().len())
            .map(|i| ind.plot_value(0, i).map(f64::to_bits))
            .collect()
    };
    let mut before = chart();
    before.set_indicator("vwap", vwap, "").unwrap();
    let plain = rows(&before);
    before.set_sessions(&sessions);
    let mut after = chart();
    after.set_sessions(&sessions);
    after.set_indicator("vwap", vwap, "").unwrap();
    assert_eq!(rows(&after), rows(&before));
    assert_ne!(rows(&after), plain, "the sessions change the rows");
}
