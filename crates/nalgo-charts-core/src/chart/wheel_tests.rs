use super::*;
use crate::bars::Bar;
use crate::chart::SMOOTH_MS;

const MIN: i64 = 60_000;
const AT: Point = Point { x: 400.0, y: 200.0 };

fn chart(smooth: bool) -> Chart {
    let bars = (0..2000)
        .map(|i| Bar {
            time: i * MIN,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN);
    c.resize(864.0, 500.0);
    c.load(bars, true);
    if smooth {
        c.set_smoothing(SMOOTH_MS);
    }
    c
}

fn newest_x(c: &Chart) -> f64 {
    c.view().x_of(1999.0, 2000, 800.0)
}

#[test]
fn a_slanted_two_finger_pan_never_zooms() {
    let mut c = chart(true);
    let space = c.view().bar_space();
    let x = newest_x(&c);
    for (k, (dx, dy)) in [
        (-3.0, 1.0),
        (-2.0, 3.0),
        (-4.0, 5.0),
        (-6.0, 1.0),
        (-1.0, 2.0),
    ]
    .iter()
    .enumerate()
    {
        c.wheel_at(*dx, *dy, AT, k as f64 * 16.0);
    }
    assert_eq!(c.view().bar_space(), space);
    assert!((newest_x(&c) - x - 16.0).abs() < 1e-9, "pans at once");
}

#[test]
fn a_new_gesture_or_a_clear_turn_changes_the_axis() {
    let mut c = chart(true);
    let space = c.view().bar_space();
    c.wheel_at(-3.0, 0.0, AT, 0.0);
    c.wheel_at(0.0, -5.0, AT, 200.0);
    let zoomed = c.view().bar_space();
    assert!(zoomed > space, "a pause starts a new gesture");
    c.wheel_at(-3.0, 0.0, AT, 400.0);
    for k in 1..=4 {
        c.wheel_at(0.0, -5.0, AT, 400.0 + f64::from(k) * 16.0);
    }
    assert!(c.view().bar_space() > zoomed, "four clear events turn it");
}

#[test]
fn a_wheel_notch_spreads_over_frames_and_keeps_its_anchor() {
    let mut c = chart(true);
    c.advance(0.0);
    let space = c.view().bar_space();
    let under = c.view().index_at(AT.x, 2000, 800.0);
    c.wheel_at(0.0, -100.0, AT, 0.0);
    assert_eq!(c.view().bar_space(), space, "nothing jumps");
    let (mut now, mut frames, mut last) = (0.0, 0, space);
    loop {
        now += 1000.0 / 60.0;
        let moving = c.advance(now).moving;
        let next = c.view().bar_space();
        assert!(next >= last && next / last < 1.05, "{last} {next}");
        assert!((c.view().index_at(AT.x, 2000, 800.0) - under).abs() < 1e-6);
        last = next;
        frames += 1;
        if !moving {
            break;
        }
    }
    assert!((12..=40).contains(&frames), "{frames}");
    assert!((last / space - 0.15_f64.exp()).abs() < 1e-9);
}

#[test]
fn a_notch_lands_at_once_without_smoothing_and_one_event_never_leaps() {
    let mut c = chart(false);
    let space = c.view().bar_space();
    c.wheel(0.0, -100.0, AT);
    assert!((c.view().bar_space() / space - 0.15_f64.exp()).abs() < 1e-9);
    let space = c.view().bar_space();
    c.wheel(0.0, 5_000.0, AT);
    assert!((space / c.view().bar_space() - 0.3_f64.exp()).abs() < 1e-9);
    assert_eq!(c.wheel(f64::NAN, 1.0, AT), Response::default());
}

#[test]
fn a_pinch_signal_zooms_about_the_pointer_at_once() {
    let mut c = chart(true);
    let space = c.view().bar_space();
    let under = c.view().index_at(AT.x, 2000, 800.0);
    c.pinch(1.05, AT);
    assert!((c.view().bar_space() / space - 1.05).abs() < 1e-9);
    assert!((c.view().index_at(AT.x, 2000, 800.0) - under).abs() < 1e-6);
    for bad in [0.0, -1.0, f64::NAN] {
        assert_eq!(c.pinch(bad, AT), Response::default());
    }
}
