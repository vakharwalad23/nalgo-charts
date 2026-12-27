use super::*;
use crate::bars::Bar;
use crate::locale::Locale;
use crate::paint::{Op, Point, Recorder};

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn look(doc: &str) -> Look {
    Look::from_json(&Json::parse(doc).unwrap()).unwrap()
}

fn chart(doc: &str) -> Chart {
    let mut c = Chart::new("1m", MIN);
    c.resize(900.0, 500.0);
    let bars = (0..200)
        .map(|i| {
            let mid = 24_500.0 + (i % 17) as f64;
            Bar {
                time: OPEN + i * MIN,
                open: mid,
                high: mid + 4.0,
                low: mid - 4.0,
                close: mid + if i % 2 == 0 { 2.0 } else { -2.0 },
                volume: 100.0,
            }
        })
        .collect();
    c.load(bars, true);
    c.set_look(look(doc));
    c
}

fn drawn(c: &Chart) -> Recorder {
    let mut r = Recorder::default();
    c.render(&mut r);
    r
}

fn strokes(r: &Recorder, color: Rgba) -> Vec<Vec<Point>> {
    r.ops
        .iter()
        .filter_map(|op| match op {
            Op::Stroke(points, s) if s.color == color => Some(points.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_look_reads_whole_or_not_at_all() {
    assert_eq!(look("{}"), Look::default());
    let l = look(
        r##"{"colors":{"up_border":"#112233","line":null},"grid":{"horizontal":false,"style":"dotted"},
            "axis":{"left":true},"labels":{"high_low":true},"legend":{"volume":false},
            "text":99,"watermark":"ACMECORP","crosshair":"solid","unit":null}"##,
    );
    assert_eq!(l.colors.up_border, Some(Rgba::rgb(0x11, 0x22, 0x33)));
    assert!(!l.grid.horizontal && l.grid.vertical);
    assert_eq!(l.grid.dash, Dash::Dotted);
    assert!(l.axis.left && l.labels.high_low && !l.legend.volume);
    assert_eq!(l.text, 16.0);
    assert_eq!(l.crosshair, Dash::Solid);
    for bad in [
        "[]",
        r#"{"grid":1}"#,
        r#"{"grid":{"horizontal":"yes"}}"#,
        r#"{"crosshair":"wavy"}"#,
        r#"{"colors":{"line":"red"}}"#,
        r#"{"unit":{"rate":0}}"#,
    ] {
        assert_eq!(Look::from_json(&Json::parse(bad).unwrap()), None, "{bad}");
    }
}

#[test]
fn grid_lines_go_and_stay_as_asked() {
    let bare = r#"{"grid":{"horizontal":false,"vertical":false}}"#;
    let c = chart(bare);
    let inside = |c: &Chart| {
        let plot = c.layout().plot;
        strokes(&drawn(c), c.theme.grid)
            .iter()
            .filter(|l| l.iter().all(|p| p.x < plot.right() && p.y > 0.0))
            .count()
    };
    let plot = c.layout().plot;
    let across = |c: &Chart| {
        strokes(&drawn(c), c.theme.grid)
            .iter()
            .filter(|l| l[0].y == l[1].y && l[1].x == plot.right())
            .count()
    };
    assert_eq!(inside(&c), 0);
    assert_eq!(across(&c), 0);
    let full = chart("{}");
    assert!(across(&full) > 3);
}

#[test]
fn a_line_marks_each_new_session_only_within_a_day() {
    let doc = r##"{"grid":{"sessions":true},"colors":{"session":"#abcdef"}}"##;
    let color = Rgba::rgb(0xab, 0xcd, 0xef);
    let mut c = chart(doc);
    assert!(strokes(&drawn(&c), color).is_empty());
    let day = crate::bars::DAY_MS;
    let bars = |step: i64| -> Vec<Bar> {
        (0..60)
            .map(|i| Bar {
                time: OPEN + (i / 20) * day + (i % 20) * step,
                open: 100.0,
                high: 101.0,
                low: 99.0,
                close: 100.0,
                volume: 1.0,
            })
            .collect()
    };
    c.load(bars(MIN), false);
    assert_eq!(strokes(&drawn(&c), color).len(), 2);
}

#[test]
fn the_axis_stands_left_and_the_bars_start_after_it() {
    let c = chart(r#"{"axis":{"left":true}}"#);
    let frame = c.frame();
    let layout = &frame.layout;
    assert_eq!(layout.axis.x, 0.0);
    assert_eq!(layout.plot.x, layout.axis.width);
    assert_eq!(layout.plot.right(), 900.0);
    let right = chart("{}");
    let shift = c.bar_x(&frame, 150) - right.bar_x(&right.frame(), 150);
    assert!((shift - layout.axis.width).abs() < 1e-9);
    assert_eq!(c.bar_at(&frame, c.bar_x(&frame, 150)), 150);
}

#[test]
fn a_wheel_over_a_left_axis_chart_keeps_the_bar_under_the_pointer() {
    let mut c = chart(r#"{"axis":{"left":true}}"#);
    let x = c.bar_x(&c.frame(), 160);
    c.wheel(0.0, -120.0, Point::new(x, 200.0));
    assert!((c.x_at(&c.frame(), 160.0) - x).abs() <= 1.0);
}

#[test]
fn an_inverted_scale_maps_both_ways_and_follows_the_pointer() {
    let c = chart(r#"{"axis":{"inverted":true}}"#);
    let s = c.frame().price;
    assert!(s.y_of(24_510.0) > s.y_of(24_500.0));
    assert!((s.value_at(s.y_of(24_507.5)) - 24_507.5).abs() < 1e-9);
    let moved = s.shifted(30.0);
    assert!((moved.y_of(24_500.0) - s.y_of(24_500.0) - 30.0).abs() < 1e-9);
    // Candle bodies keep a positive height
    let r = drawn(&c);
    assert!(r.rects_of(c.theme.up).iter().all(|b| b.height > 0.0));
}

#[test]
fn a_locked_ratio_widens_prices_as_bars_narrow() {
    let mut c = chart(r#"{"axis":{"locked_ratio":true}}"#);
    let before = (c.frame().price, c.view().bar_space());
    c.wheel(0.0, 150.0, Point::new(400.0, 200.0));
    let after = (c.frame().price, c.view().bar_space());
    let of = |(s, bar): (Scale, f64)| (s.top - s.bottom) * bar;
    assert!(after.1 < before.1);
    assert!((of(after) / of(before) - 1.0).abs() < 1e-9);
    let free = {
        let mut c = chart("{}");
        let s = c.frame().price;
        c.wheel(0.0, 150.0, Point::new(400.0, 200.0));
        let t = c.frame().price;
        (t.top - t.bottom) / (s.top - s.bottom)
    };
    assert!(
        (free - 1.0).abs() < 0.2,
        "an unlocked scale just fits: {free}"
    );
}

#[test]
fn a_price_only_fit_ignores_far_overlays() {
    let mut c = chart("{}");
    let far = "indicator \"Far\"\noverlay\nplot chart.close * 2 \"Far\"";
    c.set_indicator("far", far, "").unwrap();
    let wide = c.frame().price;
    c.set_look(look(r#"{"axis":{"price_only":true}}"#));
    let tight = c.frame().price;
    assert!(wide.top > 40_000.0 && tight.top < 25_000.0);
}

#[test]
fn units_write_the_axis_the_tag_and_the_legend() {
    let mut c = chart(r#"{"unit":{"rate":50,"prefix":"Rs ","decimals":0}}"#);
    let indian = Json::parse(r#"{"numbers":{"grouping":"indian"}}"#).unwrap();
    assert!(c.set_locale(Locale::from_json(&indian).unwrap()));
    let r = drawn(&c);
    let texts = r.texts();
    let last = c.bars().last().unwrap().close * 50.0;
    assert_eq!(last, 1_225_500.0);
    let count = texts.iter().filter(|t| **t == "Rs 12,25,500").count();
    assert!(count >= 2, "tag and legend: {texts:?}");
    assert!(c.layout().axis.width > crate::chart::PRICE_AXIS_WIDTH);
    // Labels fall on round numbers of the unit, not of the quoted price
    let (ticks, _) = c.frame().price.ticks();
    assert!(ticks.iter().all(|t| (t * 50.0 / 10.0).fract().abs() < 1e-6));
}

#[test]
fn a_change_unit_counts_from_the_first_bar_on_screen() {
    let c = chart(r#"{"unit":{"kind":"change","rate":20,"suffix":" t","decimals":0}}"#);
    let frame = c.frame();
    let (from, _) = frame.visible.unwrap();
    let first = c.bars().get(from).unwrap().close;
    assert_eq!(c.price_text(&frame.price, first, 0), "0 t");
    assert_eq!(c.price_text(&frame.price, first + 1.5, 0), "+30 t");
    // The legend keeps the quoted price
    assert_eq!(c.quoted_text(first), c.locale.numbers.text(first, 2));
}

#[test]
fn an_indexed_scale_calls_the_first_bar_a_hundred() {
    let mut c = chart(r#"{"unit":{"prefix":"$"}}"#);
    c.settings.scale = ScaleMode::Indexed;
    let frame = c.frame();
    let first = c.bars().get(frame.visible.unwrap().0).unwrap().close;
    assert_eq!(c.price_text(&frame.price, first, 2), "100.00");
    assert_eq!(c.price_text(&frame.price, first * 1.1, 2), "110.00");
}

#[test]
fn candle_outlines_and_wicks_take_their_colors() {
    let green = Rgba::rgb(1, 2, 3);
    let on = r##"{"borders":true,"colors":{"up_border":"#010203","up_wick":"#040506"}}"##;
    let r = drawn(&chart(on));
    assert!(strokes(&r, green).iter().any(|l| l.len() == 5));
    assert!(strokes(&r, Rgba::rgb(4, 5, 6)).iter().any(|l| l.len() == 2));
    let off = r##"{"borders":false,"wicks":false,"colors":{"up_border":"#010203"}}"##;
    let c = chart(off);
    let r = drawn(&c);
    assert!(strokes(&r, green).is_empty());
    let last_line = strokes(&r, c.theme.up);
    assert!(last_line.is_empty(), "no wicks: {last_line:?}");
}

#[test]
fn the_same_look_again_changes_nothing() {
    let mut c = chart(r#"{"text":13}"#);
    let before = c.revision();
    assert!(!c.set_look(look(r#"{"text":13}"#)));
    assert_eq!(c.revision(), before);
    assert!(c.set_look(Look::default()));
    assert!(c.revision() > before);
}
