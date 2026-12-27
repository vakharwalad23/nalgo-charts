use super::*;
use crate::bars::Bar;
use crate::chart::{Gesture, Pointer, PointerKind, PointerType};
use crate::paint::Point;

const MIN: i64 = 60_000;

fn chart(scale: f64) -> Chart {
    let bars = (0..600)
        .map(|i| {
            let mid = 100.0 + (i as f64 * 0.37).sin() * 5.0;
            Bar {
                time: i * MIN,
                open: mid - 0.7,
                high: mid + 1.3,
                low: mid - 1.1,
                close: mid + 0.4,
                volume: 10.0,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN);
    c.resize(937.0, 511.0);
    c.set_device_scale(scale);
    c.load(bars, true);
    c
}

fn whole(v: f64) -> bool {
    (v - v.round()).abs() < 1e-6
}

#[test]
fn a_pan_moves_every_bar_by_the_same_whole_device_pixels() {
    for scale in [1.0, 1.25, 1.5, 2.0, 2.625, 3.0] {
        let mut c = chart(scale);
        c.view.zoom(1.137, 400.0, 600, 873.0);
        let xs = |c: &Chart| -> Vec<f64> {
            let f = c.frame();
            (520..590).map(|i| c.bar_x(&f, i)).collect()
        };
        let mut before = xs(&c);
        for dx in [0.3, 1.7, -0.45, 3.21, 0.9] {
            c.pan_now(dx);
            let after = xs(&c);
            let step = (after[0] - before[0]) * scale;
            assert!(whole(step), "{scale}: {step}");
            assert!(
                (step / scale - dx).abs() <= 1.0 / scale + 1e-9,
                "{scale}: {step}"
            );
            for (a, b) in after.iter().zip(&before) {
                assert!(((a - b) * scale - step).abs() < 1e-6, "{scale}");
            }
            before = after;
        }
    }
}

#[test]
fn wicks_and_bodies_have_their_edges_on_device_pixels() {
    for scale in [1.0, 1.25, 1.5, 2.0, 2.625, 3.0] {
        let mut c = chart(scale);
        for zoom in [1.0, 1.31, 0.77, 2.2] {
            c.view.zoom(zoom, 400.0, 600, 873.0);
            let f = c.frame();
            let x = c.bar_x(&f, 560);
            for width in [c.wick_width(), c.body_width()] {
                assert!(whole((x - width / 2.0) * scale), "{scale} {width}");
                assert!(whole(width * scale), "{scale} {width}");
            }
            assert!(c.body_width() < c.view.bar_space() || c.view.bar_space() < 2.0);
        }
    }
}

#[test]
fn lines_stay_beside_their_bars_and_the_index_under_x_is_the_inverse() {
    let mut c = chart(2.0);
    c.pan_now(37.3);
    let f = c.frame();
    for i in [540, 555, 580] {
        let (bar, line) = (c.bar_x(&f, i), c.x_at(&f, i as f64));
        assert!((bar - line).abs() <= 0.25 + 1e-9);
        assert!((c.index_at(&f, line) - i as f64).abs() < 1e-9);
        assert_eq!(c.bar_at(&f, bar), i as i64);
    }
}

#[test]
fn dragging_a_hand_set_price_scale_moves_prices_by_whole_device_pixels() {
    let mut c = chart(2.0);
    c.manual = Some(c.frame().price);
    let press = |kind, y| Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(300.0, y),
    };
    c.pointer(press(PointerKind::Down, 200.0));
    c.pointer(press(PointerKind::Move, 210.0));
    assert!(matches!(c.gesture, Gesture::Pan(_)));
    let rows = |c: &Chart| {
        let p = c.frame().price;
        [97.31, 101.7, 104.02].map(|v| p.y_of(v))
    };
    let first = rows(&c);
    for k in 1..=8 {
        let y = 210.0 + f64::from(k) * 0.3;
        c.pointer(press(PointerKind::Move, y));
        let now = rows(&c);
        let step = (now[0] - first[0]) * 2.0;
        assert!(whole(step), "{step}");
        assert!((step / 2.0 - f64::from(k) * 0.3).abs() <= 0.5 + 1e-9, "{k}");
        for (a, b) in now.iter().zip(&first) {
            assert!(((a - b) * 2.0 - step).abs() < 1e-6);
        }
    }
}

#[test]
fn a_device_scale_that_makes_no_sense_counts_as_one() {
    let mut c = chart(2.0);
    for bad in [f64::NAN, 0.0, -1.0, f64::INFINITY] {
        c.set_device_scale(bad);
        assert_eq!(c.device_scale(), 1.0);
    }
    c.set_device_scale(1000.0);
    assert_eq!(c.device_scale(), 8.0);
}

#[test]
fn time_labels_keep_their_bars_when_older_bars_load_in_front() {
    let mut c = chart(1.0);
    let texts = |c: &Chart| -> Vec<(i64, String)> {
        c.time_labels(&c.frame())
            .into_iter()
            .map(|(x, text)| ((x * 100.0) as i64, text))
            .collect()
    };
    let before = texts(&c);
    assert!(before.len() > 5);
    assert!(before[0].0 < 0, "one label waits left of the screen");
    let older = (1..=7)
        .rev()
        .map(|i| Bar {
            time: -i * MIN,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.0,
            volume: 1.0,
        })
        .collect();
    assert_eq!(c.prepend(older), 7);
    assert_eq!(texts(&c), before);
}
