use nalgo_charts_core::bars::{Bar, TickEffect};
use nalgo_charts_core::chart::SMOOTH_MS;

use super::*;

const MIN: i64 = 60_000;
const T0: i64 = 1_792_122_300_000;
const FRAME: f64 = 1000.0 / 60.0;
const EMA: &str = include_str!("../indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../indicators/rsi-levels.nsl");
const LAST: usize = 119;

fn chart(smooth: bool) -> Chart {
    let bars: Vec<Bar> = (0..=LAST)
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
        .collect();
    let mut c = Chart::new("1m", MIN).with(Indicators::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c.set_indicator("ema", EMA, "").unwrap();
    c.set_indicator("rsi", RSI, "").unwrap();
    if smooth {
        c.set_smoothing(SMOOTH_MS);
        c.advance(0.0);
    }
    c
}

fn ind<'a>(c: &'a Chart, id: &str) -> &'a Indicator {
    c.indicators().find(|(i, _)| *i == id).unwrap().1
}

fn drawn(c: &Chart, id: &str) -> f64 {
    ind(c, id).drawn_value(0, LAST).unwrap()
}

fn real(c: &Chart, id: &str) -> f64 {
    ind(c, id).plot_value(0, LAST).unwrap()
}

// A trade in the forming bar, 40 above it
fn jump(c: &mut Chart) {
    let price = c.bars().last().unwrap().close + 40.0;
    let at = T0 + LAST as i64 * MIN + 1_000;
    assert_eq!(c.tick(at, price, 1.0), TickEffect::Updated);
}

fn settle(c: &mut Chart) {
    for n in 1..=600 {
        if !c.advance(f64::from(n) * FRAME).moving {
            return;
        }
    }
    panic!("never settled");
}

#[test]
fn newest_values_glide_to_the_tick_and_land_on_it() {
    let mut c = chart(true);
    let before = [real(&c, "ema"), real(&c, "rsi")];
    jump(&mut c);
    let ids = ["ema", "rsi"];
    for (id, was) in ids.iter().zip(before) {
        assert_eq!(drawn(&c, id), was);
        assert!(real(&c, id) > was);
    }
    let mut last = before;
    for n in 1..=5 {
        assert!(c.advance(f64::from(n) * FRAME).moving);
        for (id, last) in ids.iter().zip(&mut last) {
            let now = drawn(&c, id);
            assert!(now > *last && now < real(&c, id), "{id} {now}");
            *last = now;
        }
    }
    settle(&mut c);
    for id in ids {
        assert_eq!(drawn(&c, id), real(&c, id));
    }
    // Closed bars are drawn as they are throughout
    let closed = ind(&c, "ema").drawn_value(0, LAST - 1);
    assert_eq!(closed, ind(&c, "ema").plot_value(0, LAST - 1));
}

#[test]
fn a_pane_scale_glides_to_its_new_fit() {
    let mut c = chart(true);
    let before = c.frame().panes[0];
    jump(&mut c);
    let mut still = chart(false);
    jump(&mut still);
    let fit = still.frame().panes[0];
    assert!(fit.top > before.top);
    assert_eq!(c.frame().panes[0].top, before.top);
    c.advance(FRAME);
    c.advance(2.0 * FRAME);
    let mid = c.frame().panes[0].top;
    assert!(mid > before.top && mid < fit.top, "{mid}");
    settle(&mut c);
    assert_eq!(c.frame().panes[0], fit);
}

#[test]
fn a_new_bar_starts_where_it_is() {
    let mut c = chart(true);
    jump(&mut c);
    c.advance(FRAME);
    let opened = c.tick(T0 + (LAST as i64 + 1) * MIN, 101.0, 1.0);
    assert_eq!(opened, TickEffect::Opened);
    c.advance(2.0 * FRAME);
    let ema = ind(&c, "ema");
    for bar in [LAST, LAST + 1] {
        assert_eq!(ema.drawn_value(0, bar), ema.plot_value(0, bar));
    }
}

#[test]
fn without_smoothing_every_value_shows_at_once() {
    let mut c = chart(false);
    jump(&mut c);
    assert_eq!(drawn(&c, "ema"), real(&c, "ema"));
    // Turning it off lands a glide under way
    let mut c = chart(true);
    jump(&mut c);
    c.advance(FRAME);
    assert!(drawn(&c, "ema") < real(&c, "ema"));
    c.set_smoothing(0.0);
    assert_eq!(drawn(&c, "ema"), real(&c, "ema"));
}

#[test]
fn a_hidden_indicator_asks_for_no_frames() {
    let mut c = chart(true);
    for id in ["ema", "rsi"] {
        assert!(c.set_indicator_visible(id, false));
    }
    c.advance(FRAME);
    jump(&mut c);
    settle(&mut c);
    assert_eq!(drawn(&c, "ema"), real(&c, "ema"));
}
