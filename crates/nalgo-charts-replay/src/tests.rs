use nalgo_charts_core::chart::{Modifiers, PointerKind, PointerType};
use nalgo_charts_core::paint::{Op, Recorder, text_width};
use nalgo_charts_indicators::{Indicators, IndicatorsChart};

use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");

fn bars(n: i64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
            Bar {
                time: OPEN + i * MIN,
                open: mid - 3.0,
                high: mid + 8.0,
                low: mid - 8.0,
                close: mid + 3.0,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect()
}

fn chart(n: i64) -> Chart {
    let mut c = Chart::new("1m", MIN)
        .with(Indicators::default())
        .with(Replay::default());
    c.resize(800.0, 500.0);
    c.load(bars(n), true);
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    c
}

fn rows(c: &Chart) -> Vec<String> {
    let (_, ind) = c.indicators().next().unwrap();
    (0..c.bars().len())
        .map(|i| format!("{:?}", ind.row(i)))
        .collect()
}

fn fresh(n: i64) -> Vec<String> {
    let mut c = Chart::new("1m", MIN)
        .with(Indicators::default())
        .with(Replay::default());
    c.resize(800.0, 500.0);
    c.load(bars(n), false);
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    rows(&c)
}

fn key(code: &str, shift: bool) -> Key {
    Key {
        code: code.into(),
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
        repeat: false,
    }
}

#[test]
fn start_shows_closed_bars_up_to_the_time_with_fresh_indicators() {
    let mut c = chart(200);
    assert!(c.start_replay(OPEN + 99 * MIN + 30_000));
    assert_eq!(c.replay(), Some((100, 200)));
    assert_eq!(c.bars().len(), 100);
    assert_eq!(c.bars().closed(), 100);
    assert_eq!(rows(&c), fresh(100));
    assert!(c.view().at_home());
    assert!(c.start_replay(OPEN - MIN));
    assert_eq!(c.replay(), Some((1, 200)));
    assert!(
        !Chart::new("1m", MIN)
            .with(Indicators::default())
            .with(Replay::default())
            .start_replay(OPEN)
    );
}

#[test]
fn steps_follow_like_live_closes_and_the_last_step_ends_replay() {
    let mut c = chart(60);
    c.start_replay(OPEN + 49 * MIN);
    for _ in 0..5 {
        assert!(c.replay_step());
    }
    assert_eq!(c.replay(), Some((55, 60)));
    assert_eq!(rows(&c), fresh(55));
    for _ in 0..4 {
        c.replay_step();
    }
    assert_eq!(c.replay(), Some((59, 60)));
    c.replay_step();
    assert_eq!(c.replay(), None);
    assert_eq!(c.bars().len(), 60);
    assert_eq!(c.bars().closed(), 59);
    assert!(!c.replay_step());
}

#[test]
fn back_hides_the_newest_bar_down_to_one() {
    let mut c = chart(30);
    c.start_replay(OPEN + MIN);
    assert!(c.replay_back());
    assert_eq!(c.replay(), Some((1, 30)));
    assert!(!c.replay_back());
    c.replay_step();
    c.replay_step();
    assert!(c.replay_back());
    assert_eq!(c.bars().len(), 2);
    assert_eq!(rows(&c), fresh(2));
}

#[test]
fn ticks_wait_in_the_full_bars_and_history_keeps_the_count() {
    let mut c = chart(50);
    c.start_replay(OPEN + 20 * MIN);
    let before = c.bars().len();
    let revision = c.revision();
    let last = OPEN + 49 * MIN;
    assert_eq!(c.tick(last + MIN + 1, 24_600.0, 5.0), TickEffect::Ignored);
    assert_eq!(c.revision(), revision);
    assert_eq!(c.bars().len(), before);
    let older: Vec<Bar> = bars(5)
        .into_iter()
        .map(|b| Bar {
            time: b.time - 10 * MIN,
            ..b
        })
        .collect();
    assert_eq!(c.prepend(older), 5);
    assert_eq!(c.replay(), Some((26, 56)));
    assert!(c.stop_replay());
    assert_eq!(c.bars().len(), 56);
    assert_eq!(c.bars().last().unwrap().close, 24_600.0);
    assert!(!c.stop_replay());
}

#[test]
fn a_load_ends_replay() {
    let mut c = chart(50);
    c.start_replay(OPEN + 20 * MIN);
    c.load(bars(10), true);
    assert_eq!(c.replay(), None);
    assert_eq!(c.bars().len(), 10);
}

#[test]
fn pick_mode_starts_at_the_bar_under_the_press() {
    let mut c = chart(300);
    c.set_replay_pick(true);
    let x = 400.0;
    let index = c.bar_at(&c.frame(), x) as usize;
    let r = c.pointer(Pointer {
        kind: PointerKind::Down,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, 200.0),
    });
    assert!(r.events.contains(&ChartEvent::Changed("replay")));
    assert!(!c.replay_pick());
    assert_eq!(c.replay(), Some((index + 1, 300)));
    let mut rec = Recorder::default();
    c.render(&mut rec);
    assert!(rec.texts().iter().any(|t| t.starts_with("Replay ")));
}

#[test]
fn keys_step_cancel_pick_and_leave_replay() {
    let mut c = chart(100);
    c.set_replay_pick(true);
    c.key(&key("Escape", false));
    assert!(!c.replay_pick());
    c.start_replay(OPEN + 10 * MIN);
    c.key(&key("ArrowRight", true));
    assert_eq!(c.replay(), Some((12, 100)));
    c.key(&key("ArrowLeft", true));
    assert_eq!(c.replay(), Some((11, 100)));
    c.key(&key("ArrowRight", false));
    assert_eq!(c.replay(), Some((11, 100)));
    c.key(&key("Escape", false));
    assert_eq!(c.replay(), None);
}

#[test]
fn a_chart_without_the_plugin_never_replays() {
    let mut c = Chart::new("1m", MIN);
    c.load(bars(10), true);
    c.set_replay_pick(true);
    assert!(!c.start_replay(OPEN) && !c.replay_step() && !c.replay_back() && !c.stop_replay());
    assert!(c.replay().is_none() && !c.replay_pick());
}

#[test]
fn the_replay_text_never_meets_the_legend() {
    for width in [320.0, 390.0, 639.0, 800.0] {
        let mut c = chart(1000);
        c.resize(width, 500.0);
        c.start_replay(OPEN + 500 * MIN);
        let mut rec = Recorder::default();
        c.render(&mut rec);
        let texts: Vec<_> = (rec.ops.iter())
            .filter_map(|op| match op {
                Op::Text(text, at, style) => Some((text.as_str(), *at, style.size)),
                _ => None,
            })
            .collect();
        let (text, at, size) = *texts.iter().find(|t| t.0.starts_with("Replay ")).unwrap();
        let left = at.x - text_width(text, size);
        let plot = c.frame().layout.plot;
        for (other, to, _) in texts.iter().filter(|t| t.0 != text && plot.contains(t.1)) {
            let apart = to.x + text_width(other, size) < left || (to.y - at.y).abs() >= size;
            assert!(
                apart,
                "{other} at {to:?} meets {text} at {at:?}, {width} wide"
            );
        }
    }
}
