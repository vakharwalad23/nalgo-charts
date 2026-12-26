use super::*;
use crate::bars::TickEffect;
use crate::chart::{Chart, Layer};
use crate::paint::{Op, Recorder};

const MIN: i64 = 60_000;
const T0: i64 = 1_792_122_300_000;
const FRAME: f64 = 1000.0 / 60.0;

fn bars(n: usize) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let p = 100.0 + (i as f64 * 0.4).sin() * 5.0;
            Bar {
                time: T0 + i as i64 * MIN,
                open: p,
                high: p + 1.0,
                low: p - 1.0,
                close: p + 0.5,
                volume: 1_000.0,
            }
        })
        .collect()
}

fn chart(smooth: bool) -> Chart {
    let mut c = Chart::new("1m", MIN);
    c.resize(800.0, 500.0);
    c.load(bars(60), true);
    if smooth {
        c.set_smoothing(SMOOTH_MS);
    }
    c
}

// The time inside the forming bar a tick carries
fn in_last(c: &Chart) -> i64 {
    c.bars().last().map_or(T0, |b| b.time) + 1_000
}

// Steps frames until nothing moves; answers the frames taken and the time reached
fn settle(c: &mut Chart, mut now: f64) -> (usize, f64) {
    for n in 1..=600 {
        now += FRAME;
        if !c.advance(now).moving {
            return (n, now);
        }
    }
    panic!("never settled");
}

#[test]
fn off_by_default_and_draws_every_tick_at_once() {
    let mut c = chart(false);
    assert_eq!(c.smoothing(), 0.0);
    let close = c.bars().last().unwrap().close;
    c.tick(in_last(&c), close + 0.8, 1.0);
    assert_eq!(c.advance(0.0), Advance::default());
    assert_eq!(c.drawn_last().unwrap().close, close + 0.8);
}

#[test]
fn the_forming_bar_glides_to_the_tick_and_lands_on_it() {
    let mut c = chart(true);
    c.advance(0.0);
    let before = *c.bars().last().unwrap();
    let price = before.close + 0.9;
    assert_eq!(c.tick(in_last(&c), price, 1.0), TickEffect::Updated);
    assert_eq!(c.drawn_last().unwrap().close, before.close);
    let mut now = 0.0;
    let mut last = before.close;
    let mut frames = 0;
    loop {
        now += FRAME;
        let a = c.advance(now);
        frames += 1;
        let shown = c.drawn_last().unwrap().close;
        assert!(
            shown >= last && shown <= price,
            "{shown} leaves {last}..{price}"
        );
        last = shown;
        if !a.moving {
            assert!(a.redraw);
            break;
        }
        assert!(frames < 60);
    }
    assert_eq!(c.drawn_last().unwrap().close, price);
    // The two stages start slow: the first frame covers well under a fifth of the way
    let mut d = chart(true);
    d.advance(0.0);
    d.tick(in_last(&d), price, 1.0);
    d.advance(FRAME);
    let first = d.drawn_last().unwrap().close - before.close;
    assert!(
        first > 0.0 && first < 0.2 * (price - before.close),
        "{first}"
    );
    assert!(d.advance(FRAME * 200.0).redraw);
}

#[test]
fn shown_values_stay_inside_the_real_bar_whatever_the_ticks() {
    let mut c = chart(true);
    c.set_smoothing(80.0);
    let mut now = 0.0;
    c.advance(now);
    let mut seed: u64 = 7;
    let t = in_last(&c);
    let mut price = c.bars().last().unwrap().close;
    for k in 0..400 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        price += ((seed >> 33) % 41) as f64 / 20.0 - 1.0;
        c.tick(t + k, price, 1.0);
        for _ in 0..(seed % 3) {
            now += FRAME;
            c.advance(now);
            let real = *c.bars().last().unwrap();
            let shown = c.drawn_last().unwrap();
            let ha = c.drawn_series_bar(c.bars().len() - 1).unwrap();
            for v in [shown.open, shown.close, shown.high, shown.low] {
                assert!(
                    v >= real.low - 1e-9 && v <= real.high + 1e-9,
                    "{v} out of {real:?}"
                );
            }
            assert!(shown.low <= shown.open.min(shown.close) + 1e-9);
            assert!(shown.high >= shown.open.max(shown.close) - 1e-9);
            assert!(ha.low <= ha.high);
            assert!(shown.volume <= real.volume + 1e-9);
        }
    }
    settle(&mut c, now);
    assert_eq!(c.drawn_last(), c.bars().last().copied());
}

#[test]
fn a_settled_chart_asks_for_no_frames_and_keeps_its_base() {
    let mut c = chart(true);
    c.advance(0.0);
    let a = c.advance(FRAME);
    assert_eq!(a, Advance::default());
    let close = c.bars().last().unwrap().close;
    let key = c.base_key(&c.frame());
    c.tick(in_last(&c), close + 0.1, 0.0);
    let (_, now) = settle(&mut c, FRAME);
    assert_eq!(c.base_key(&c.frame()), key);
    assert_eq!(c.advance(now + FRAME), Advance::default());
}

#[test]
fn the_price_scale_glides_when_a_tick_steps_it() {
    let mut c = chart(true);
    c.advance(0.0);
    let before = c.frame().price;
    let high = before.top + 10.0;
    c.tick(in_last(&c), high, 1.0);
    let target = c.target_frame().price;
    assert!(target.top > before.top);
    assert_eq!(c.frame().price.top, before.top);
    let mut now = 0.0;
    let mut top = before.top;
    loop {
        now += FRAME;
        let moving = c.advance(now).moving;
        let shown = c.frame().price.top;
        assert!(shown >= top && shown <= target.top);
        top = shown;
        if !moving {
            break;
        }
    }
    assert_eq!(c.frame().price, target);
}

#[test]
fn a_reset_near_home_glides_the_scale_and_lands_there() {
    let mut c = chart(true);
    c.advance(0.0);
    let top = c.frame().price.top;
    c.tick(in_last(&c), top + 10.0, 1.0);
    c.advance(FRAME);
    assert_ne!(c.frame().price, c.target_frame().price);
    let shown = c.frame().price;
    c.reset_view();
    assert_eq!(c.frame().price, shown, "a reset starts from what shows");
    c.tick(in_last(&c) + MIN, 100.0, 1.0);
    assert!(c.view().shift() > 0.0);
    c.reset_view();
    let mut now = FRAME;
    while c.advance(now).moving {
        now += FRAME;
        assert!(now < 2_000.0);
    }
    assert_eq!(c.view().shift(), 0.0);
    assert!(c.view().at_home());
    assert_eq!(c.frame().price, c.target_frame().price);
}

#[test]
fn a_new_bar_slides_in_from_where_the_last_one_stood() {
    let mut c = chart(true);
    c.advance(0.0);
    let n = c.bars().len();
    let f = c.frame();
    let x_before = c.view().x_of((n - 1) as f64, n, f.layout.plot.width);
    let next = c.bars().last().unwrap().time + MIN;
    assert_eq!(c.tick(next, 100.0, 1.0), TickEffect::Opened);
    let x_after = c.view().x_of((n - 1) as f64, n + 1, f.layout.plot.width);
    assert!((x_after - x_before).abs() < 1e-9, "{x_before} {x_after}");
    let mut now = 0.0;
    let mut keys = std::collections::BTreeSet::new();
    loop {
        now += FRAME;
        let moving = c.advance(now).moving;
        keys.insert(c.base_key(&c.frame()));
        if !moving {
            break;
        }
    }
    assert!(keys.len() > 5);
    assert_eq!(c.view().shift(), 0.0);
    let home = c.view().x_of(n as f64, n + 1, f.layout.plot.width);
    assert!((home - x_before).abs() < 1e-9);
}

#[test]
fn a_frame_after_a_still_spell_steps_one_frame_not_the_whole_wait() {
    let mut c = chart(true);
    c.advance(0.0);
    c.advance(FRAME);
    let close = c.bars().last().unwrap().close;
    c.tick(in_last(&c), close + 1.0, 1.0);
    c.advance(60_000.0);
    let moved = c.drawn_last().unwrap().close - close;
    assert!(moved > 0.0 && moved < 0.2, "{moved}");
}

#[test]
fn the_gliding_bar_draws_soft_edges_and_the_tag_reads_the_real_price() {
    let mut c = chart(true);
    c.advance(0.0);
    let close = c.bars().last().unwrap().close;
    c.tick(in_last(&c), close + 0.77, 1.0);
    c.advance(FRAME);
    let mut r = Recorder::default();
    c.render_layer(&mut r, Layer::Live);
    let mut t = Recorder::default();
    c.render_layer(&mut t, Layer::Top);
    let texts: Vec<String> = t
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Text(s, ..) => Some(s.clone()),
            _ => None,
        })
        .collect();
    let real = crate::chart::format_price(close + 0.77, 2);
    assert!(texts.contains(&real), "{texts:?} has no {real}");
    // The plain painter draws the soft rectangles as rectangles, wick and body
    let rects = r.ops.iter().filter(|o| matches!(o, Op::Rect(..))).count();
    assert!(rects >= 2);
    assert!(!r.ops.iter().any(|o| matches!(o, Op::Stroke(..))));
}

#[test]
fn smoothing_is_held_to_its_range() {
    let mut c = chart(false);
    c.set_smoothing(f64::NAN);
    assert_eq!(c.smoothing(), 0.0);
    c.set_smoothing(10_000.0);
    assert_eq!(c.smoothing(), MAX_SMOOTH_MS);
    c.set_smoothing(-1.0);
    assert_eq!(c.smoothing(), 0.0);
}
