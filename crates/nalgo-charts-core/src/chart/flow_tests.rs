use super::*;
use crate::bars::Bar;
use crate::chart::Frame;
use crate::chart::events::{Key, Modifiers, Pointer, PointerKind, PointerType};
use crate::chart::{Gesture, SMOOTH_MS};
use crate::paint::Point;
use crate::plugin::{Hooks, Plugin};

const MIN: i64 = 60_000;
const FRAME: f64 = 1000.0 / 60.0;

fn wave(i: i64) -> Bar {
    let mid = 100.0 + (i as f64 * 0.05).sin() * 20.0;
    Bar {
        time: i * MIN,
        open: mid - 0.5,
        high: mid + 1.0,
        low: mid - 1.0,
        close: mid + 0.5,
        volume: 10.0,
    }
}

fn chart(count: i64) -> Chart {
    let bars = (0..count).map(wave).collect();
    let mut c = Chart::new("1m", MIN);
    c.resize(864.0, 500.0);
    c.load(bars, false);
    c.set_smoothing(SMOOTH_MS);
    c.advance(0.0);
    c
}

fn at(kind: PointerKind, device: PointerType, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device,
        at: Point::new(x, y),
    }
}

fn newest_x(c: &Chart) -> f64 {
    let n = c.bars().len();
    c.view().x_of(n as f64 - 1.0, n, 800.0)
}

// Drags by `step` a frame for ten frames and releases; the time of the release
fn throw(c: &mut Chart, device: PointerType, step: f64) -> f64 {
    c.pointer_at(at(PointerKind::Down, device, 300.0, 200.0), 0.0);
    for k in 1..=10 {
        let k = f64::from(k);
        let p = at(PointerKind::Move, device, 300.0 + step * k, 200.0);
        c.pointer_at(p, k * FRAME);
    }
    let end = 10.0 * FRAME;
    let p = at(PointerKind::Up, device, 300.0 + step * 10.0, 200.0);
    c.pointer_at(p, end);
    end
}

fn settle(c: &mut Chart, mut now: f64, dt: f64) -> usize {
    for frames in 1..2_000 {
        now += dt;
        if !c.advance(now).moving {
            return frames;
        }
    }
    panic!("never settles");
}

#[test]
fn a_flick_runs_out_the_same_way_at_any_frame_rate() {
    let mut ends = Vec::new();
    for dt in [1000.0 / 60.0, 1000.0 / 120.0] {
        let mut c = chart(5_000);
        let t = throw(&mut c, PointerType::Touch, 16.0);
        assert!(c.flow.flicking());
        let released = newest_x(&c);
        let first = c.advance(t);
        assert!(first.redraw && first.moving);
        let mut last = newest_x(&c) - released;
        assert!(last > 10.0 && last <= 16.5, "carries on at speed: {last}");
        let mut now = t;
        let mut frames = 1;
        loop {
            let from = newest_x(&c);
            now += dt;
            let moving = c.advance(now).moving;
            let step = (newest_x(&c) - from) / dt * FRAME;
            assert!(step >= 0.0 && step <= last + 0.5, "only slows: {step}");
            last = step.max(0.0);
            frames += 1;
            if !moving {
                break;
            }
        }
        assert!(frames > 30, "{frames}");
        ends.push(newest_x(&c) - released);
    }
    // 0.96 px a millisecond over a third of a second
    assert!((ends[0] - 310.0).abs() < 15.0, "{ends:?}");
    assert!((ends[0] - ends[1]).abs() < 2.0, "{ends:?}");
}

#[test]
fn a_mouse_a_slow_drag_and_a_rest_before_the_release_do_not_flick() {
    let mut c = chart(5_000);
    throw(&mut c, PointerType::Mouse, 16.0);
    assert!(!c.flow.flicking());
    let mut c = chart(5_000);
    throw(&mut c, PointerType::Touch, 1.0);
    assert!(!c.flow.flicking());
    let mut c = chart(5_000);
    let touch = PointerType::Touch;
    c.pointer_at(at(PointerKind::Down, touch, 300.0, 200.0), 0.0);
    c.pointer_at(at(PointerKind::Move, touch, 350.0, 200.0), 16.0);
    c.pointer_at(at(PointerKind::Move, touch, 400.0, 200.0), 32.0);
    c.pointer_at(at(PointerKind::Up, touch, 400.0, 200.0), 100.0);
    assert!(!c.flow.flicking());
}

// Takes every click, as click trading does
struct Clicks;

impl Plugin for Clicks {
    fn id(&self) -> &'static str {
        "clicks"
    }

    fn hooks(&self) -> Hooks {
        Hooks::CLICK
    }

    fn click(&mut self, _: &mut Chart, _: &Frame, _: Point) -> Option<Response> {
        Some(Response::with(ChartEvent::Changed("clicks")))
    }

    fn takes_clicks(&self) -> bool {
        true
    }
}

#[test]
fn a_press_catches_a_flick_and_is_no_click() {
    let mut c = chart(5_000).with(Clicks);
    let t = throw(&mut c, PointerType::Touch, 16.0);
    c.advance(t + FRAME);
    let x = newest_x(&c);
    c.pointer_at(
        at(PointerKind::Down, PointerType::Touch, 200.0, 200.0),
        t + 40.0,
    );
    c.advance(t + 48.0);
    assert_eq!(newest_x(&c), x);
    let up = at(PointerKind::Up, PointerType::Touch, 200.0, 200.0);
    assert!(c.pointer_at(up, t + 60.0).events.is_empty());
}

#[test]
fn a_flick_stops_at_the_oldest_bar_and_asks_for_more_on_the_way() {
    let mut c = chart(600);
    let mut now = 0.0_f64;
    let mut asked = 0;
    for _ in 0..6 {
        let t = throw(&mut c, PointerType::Touch, 60.0);
        now = now.max(t);
        for _ in 0..200 {
            now += FRAME;
            let a = c.advance(now);
            asked += usize::from(a.need_history);
            if !a.moving {
                break;
            }
        }
    }
    assert!(!c.flow.flicking());
    assert_eq!(c.view().visible(600, 800.0).map(|v| v.0), Some(0));
    assert!(asked <= 1, "asked once: {asked}");
    assert!(c.history_asked);
}

#[test]
fn history_is_asked_for_a_screen_before_the_edge() {
    let mut c = chart(2_000);
    c.view.zoom(0.3, 0.0, 2_000, 800.0);
    let mut first = None;
    while first.is_none() {
        if !c.pan_now(100.0).events.is_empty() {
            first = c.view().visible(2_000, 800.0);
        }
    }
    let (from, to) = first.unwrap_or_default();
    assert!(from > 100 && from < to - from, "{from} {to}");
}

#[test]
fn a_reset_glides_home_from_near_and_lands_from_far() {
    let mut c = chart(5_000);
    c.pan_now(900.0);
    c.view.zoom(1.7, 400.0, 5_000, 800.0);
    let start = newest_x(&c);
    c.reset_view();
    assert_eq!(newest_x(&c), start);
    let frames = settle(&mut c, 0.0, FRAME);
    assert!((10..60).contains(&frames), "{frames}");
    let mut landed = chart(5_000);
    landed.land_view();
    assert_eq!(newest_x(&c), newest_x(&landed));
    assert_eq!(c.view().bar_space(), landed.view().bar_space());
    c.pan_now(9_000.0);
    c.reset_view();
    assert_eq!(newest_x(&c), newest_x(&landed));
}

#[test]
fn keys_pan_and_zoom_over_a_few_frames_and_add_up() {
    let mut c = chart(5_000);
    let key = |code: &str| Key {
        code: code.into(),
        modifiers: Modifiers::default(),
        repeat: false,
    };
    let x = newest_x(&c);
    c.key(&key("ArrowLeft"));
    c.key(&key("ArrowLeft"));
    assert_eq!(newest_x(&c), x);
    settle(&mut c, 0.0, FRAME);
    assert!((newest_x(&c) - x - 160.0).abs() < 1e-6);
    let space = c.view().bar_space();
    c.key(&key("Equal"));
    settle(&mut c, 5_000.0, FRAME);
    assert!((c.view().bar_space() / space - 1.25).abs() < 1e-6);
}

#[test]
fn the_fitted_price_scale_glides_while_the_view_pans() {
    let mut c = chart(5_000);
    c.view.zoom(4.0, 800.0, 5_000, 800.0);
    c.touch();
    c.advance(0.0);
    let mut now = 0.0_f64;
    let (mut most, mut travel, mut last) = (0.0_f64, 0.0_f64, c.frame().price);
    for _ in 0..60 {
        now += FRAME;
        c.pan_now(16.0);
        assert_eq!(c.frame().price.top, last.top, "input alone moves no price");
        c.advance(now);
        let next = c.frame().price;
        let px = (next.top - last.top).abs() / (last.top - last.bottom) * last.height;
        most = most.max(px);
        travel += px;
        last = next;
    }
    assert!(travel > 100.0, "the scale follows the bars: {travel}");
    assert!(most < 40.0, "in small steps: {most}");
}

#[test]
fn a_drag_that_goes_up_frees_the_price_scale_without_a_jump() {
    let mut c = chart(5_000);
    let mouse = PointerType::Mouse;
    c.pointer(at(PointerKind::Down, mouse, 300.0, 200.0));
    for k in 1..=8 {
        c.pointer(at(
            PointerKind::Move,
            mouse,
            300.0 + f64::from(k) * 10.0,
            200.0 + f64::from(k) * 3.0,
        ));
    }
    assert!(!c.price_scale_is_manual(), "a slanted pan keeps the fit");
    let row = c.frame().price.y_of(100.0);
    let mut last = row;
    for k in 1..=20 {
        c.pointer(at(
            PointerKind::Move,
            mouse,
            380.0,
            224.0 + f64::from(k) * 4.0,
        ));
        let next = c.frame().price.y_of(100.0);
        assert!((next - last).abs() <= 5.0, "{last} {next}");
        last = next;
    }
    assert!(c.price_scale_is_manual());
    assert!(last - row > 40.0);
    c.pointer(at(PointerKind::Up, mouse, 380.0, 304.0));
    let layout = c.layout();
    let button = c.auto_button(&layout).unwrap_or_default();
    assert!(
        button.width > 0.0 && button.right() <= layout.axis.x,
        "clear of the corner"
    );
    let shown = c.frame().price;
    c.pointer(at(PointerKind::Down, mouse, button.x + 5.0, button.y + 5.0));
    c.pointer(at(PointerKind::Up, mouse, button.x + 5.0, button.y + 5.0));
    assert!(!c.price_scale_is_manual());
    assert!((c.frame().price.top - shown.top).abs() < 0.1, "glides back");
    settle(&mut c, 0.0, FRAME);
    assert_eq!(c.frame().price, c.target_frame().price);
}

#[test]
fn a_double_click_on_the_price_axis_fits_it_again() {
    let mut c = chart(500);
    let mouse = PointerType::Mouse;
    c.pointer_at(at(PointerKind::Down, mouse, 830.0, 200.0), 0.0);
    c.pointer_at(at(PointerKind::Move, mouse, 830.0, 260.0), 10.0);
    c.pointer_at(at(PointerKind::Up, mouse, 830.0, 260.0), 20.0);
    assert!(c.price_scale_is_manual());
    for t in [1_000.0, 2_000.0] {
        c.pointer_at(at(PointerKind::Down, mouse, 830.0, 260.0), t);
        c.pointer_at(at(PointerKind::Up, mouse, 830.0, 260.0), t + 50.0);
        assert!(c.price_scale_is_manual(), "two slow clicks do nothing");
    }
    c.pointer_at(at(PointerKind::Down, mouse, 830.0, 261.0), 2_200.0);
    c.pointer_at(at(PointerKind::Up, mouse, 830.0, 261.0), 2_250.0);
    assert!(!c.price_scale_is_manual());
}

#[test]
fn a_drag_starts_without_a_jump() {
    for (device, slop) in [(PointerType::Mouse, 3.0), (PointerType::Touch, 8.0)] {
        let mut c = chart(5_000);
        let x = newest_x(&c);
        c.pointer(at(PointerKind::Down, device, 300.0, 200.0));
        c.pointer(at(PointerKind::Move, device, 300.0 + slop, 200.0));
        assert_eq!(newest_x(&c), x);
        c.pointer(at(PointerKind::Move, device, 301.0 + slop, 200.0));
        assert!((newest_x(&c) - x - 1.0).abs() < 1e-9);
    }
}

#[test]
fn two_fingers_pan_and_zoom_together() {
    let mut c = chart(5_000);
    let finger = |kind, id, x| Pointer {
        id,
        ..at(kind, PointerType::Touch, x, 200.0)
    };
    c.pointer(finger(PointerKind::Down, 1, 300.0));
    c.pointer(finger(PointerKind::Down, 2, 400.0));
    let (left, right) = (
        c.view().index_at(300.0, 5_000, 800.0),
        c.view().index_at(400.0, 5_000, 800.0),
    );
    for k in 1..=20 {
        let k = f64::from(k);
        c.pointer(finger(PointerKind::Move, 1, 300.0 + k));
        c.pointer(finger(PointerKind::Move, 2, 400.0 + 5.0 * k));
    }
    assert!((c.view().index_at(320.0, 5_000, 800.0) - left).abs() < 0.5);
    assert!((c.view().index_at(500.0, 5_000, 800.0) - right).abs() < 0.5);
    c.pointer(finger(PointerKind::Up, 2, 500.0));
    assert!(matches!(c.gesture, Gesture::Pan(_)));
    let x = newest_x(&c);
    c.pointer(finger(PointerKind::Move, 1, 325.0));
    assert!((newest_x(&c) - x - 5.0).abs() < 1e-9);
}

#[test]
fn a_load_ends_every_motion() {
    let mut c = chart(5_000);
    throw(&mut c, PointerType::Touch, 16.0);
    c.wheel_at(0.0, -100.0, Point::new(1.0, 1.0), 0.0);
    let bars = c.bars().as_slice().to_vec();
    c.load(bars, false);
    assert!(c.flow.idle());
    assert!(!c.advance(10_000.0).moving);
    assert!(c.view().at_home());
}

#[test]
fn a_page_of_history_runs_the_indicators_over_several_frames() {
    let mut c = Chart::new("1m", MIN);
    c.resize(800.0, 500.0);
    c.set_smoothing(SMOOTH_MS);
    let page = |from: i64, n: i64| (from..from + n).map(wave).collect::<Vec<_>>();
    c.load(page(5_000, 900), false);
    let rsi = include_str!("../../../nalgo-charts-indicators/indicators/rsi-levels.nsl");
    c.set_indicator("rsi", rsi, "").unwrap();
    let value = |c: &Chart, bar: usize| c.indicators().next().unwrap().1.plot_value(0, bar);
    let newest = value(&c, 899);
    assert_eq!(c.prepend(page(2_000, 3_000)), 3_000);
    assert_eq!(value(&c, 3_899), newest, "what is on screen stays");
    assert_eq!(value(&c, 2_000), None);
    let mut frames = 0;
    let mut now = 0.0;
    while c.advance(now).moving {
        now += 16.0;
        frames += 1;
    }
    assert_eq!(frames, 9, "a slice of the bars in each frame");
    assert!(value(&c, 2_000).is_some());
    // A table of sessions the chart already has starts nothing
    c.set_sessions(&[]);
    assert!(!c.advance(now + 16.0).moving);
    c.set_sessions(&[(0, 1)]);
    c.set_smoothing(0.0);
    assert!(c.indicators().all(|(_, i)| !i.rebuilding()));
}
