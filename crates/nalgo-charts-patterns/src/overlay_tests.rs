use nalgo_charts_core::bars::{Bar, TickEffect};
use nalgo_charts_core::chart::{
    ChartEvent, Cursor, Key, Layer, Modifiers, Pointer, PointerKind, PointerType, Response,
};
use nalgo_charts_core::paint::{Dash, Op, Recorder};
use nalgo_charts_core::plugin::{Hooks, Plugin};
use nalgo_charts_core::price::InstrumentTerms;

use super::*;
use crate::{Direction, PatternEvent, PatternPick, PatternScan, PatternsChart, Scale};

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;
const MEDIUM: [Scale; 1] = [Scale::Medium];

fn bars(points: &[(i64, f64)]) -> Vec<Bar> {
    let mut out = Vec::new();
    for leg in points.windows(2) {
        let ((i0, p0), (i1, p1)) = (leg[0], leg[1]);
        for i in i0..i1 {
            let c = p0 + (p1 - p0) * (i - i0) as f64 / (i1 - i0) as f64;
            out.push(Bar {
                time: OPEN + i * MIN,
                open: c,
                high: c + 0.2,
                low: c - 0.2,
                close: c,
                volume: 100.0,
            });
        }
    }
    out
}

// Two tops at 110 with a low at 104 between them, still forming on the last bar
fn forming() -> Vec<Bar> {
    bars(&[
        (0, 100.0),
        (20, 110.0),
        (35, 104.0),
        (50, 110.0),
        (58, 105.2),
    ])
}

fn chart(bars: Vec<Bar>, last_forming: bool) -> Chart {
    let mut c = Chart::new("1m", MIN).with(Patterns::default());
    c.resize(900.0, 500.0);
    c.set_terms(InstrumentTerms {
        tick_size: rust_decimal::dec!(0.05),
        ..InstrumentTerms::default()
    });
    c.load(bars, last_forming);
    c
}

fn point(kind: PointerKind, at: Point) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at,
    }
}

fn tap(c: &mut Chart, at: Point) -> Vec<ChartEvent> {
    let mut events = c.pointer(point(PointerKind::Down, at)).events;
    events.extend(c.pointer(point(PointerKind::Up, at)).events);
    events
}

fn held(c: &Chart) -> &Patterns {
    c.plugin().unwrap()
}

fn selected(pick: Option<PatternPick>) -> ChartEvent {
    ChartEvent::plugin(PatternEvent::Selected(pick))
}

// What each event says of the selected pattern; every one must
fn told(events: &[ChartEvent]) -> Vec<&Option<PatternPick>> {
    let mut out = Vec::new();
    for event in events {
        let PatternEvent::Selected(pick) = event.of().unwrap();
        out.push(pick);
    }
    out
}

fn label_center(c: &Chart) -> Point {
    let r = held(c).placed_patterns(c, &c.frame())[0].label;
    Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

fn texts(c: &Chart, layer: Layer) -> Vec<String> {
    let mut p = Recorder::default();
    c.render_layer(&mut p, layer);
    p.texts().iter().map(|t| (*t).to_owned()).collect()
}

fn names_a_top(texts: &[String]) -> bool {
    texts.iter().any(|t| t.starts_with("Double top"))
}

#[test]
fn patterns_show_only_when_switched_on_and_in_the_overlay_layer() {
    let mut c = chart(forming(), false);
    assert!(!names_a_top(&texts(&c, Layer::Full)));
    c.set_patterns(&MEDIUM, 1);
    assert!(names_a_top(&texts(&c, Layer::Full)));
    assert!(names_a_top(&texts(&c, Layer::Overlay)));
    for other in [Layer::Base, Layer::Live, Layer::Top, Layer::Pointer] {
        assert!(!names_a_top(&texts(&c, other)), "{other:?}");
    }
    c.set_patterns(&MEDIUM, 10);
    assert!(!names_a_top(&texts(&c, Layer::Full)), "below the quality");
    c.set_patterns(&[], 1);
    assert!(!names_a_top(&texts(&c, Layer::Full)));
}

#[test]
fn a_tap_on_the_label_selects_and_shows_the_levels() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let at = label_center(&c);
    let events = tap(&mut c, at);
    let [Some(pick)] = told(&events)[..] else {
        panic!("{events:?}");
    };
    assert_eq!((pick.kind, pick.stage), ("double_top", Stage::Forming));
    assert_eq!(pick.expected, Expected::Down);
    let breakout = pick.breakout.unwrap();
    assert!(
        (breakout % rust_decimal::dec!(0.05)).is_zero(),
        "{breakout}"
    );
    assert!(pick.target.unwrap() < breakout);
    assert!(pick.invalidation.unwrap() > breakout);
    let shown = texts(&c, Layer::Overlay);
    assert!(shown.iter().any(|t| t.starts_with("Breakout ")));
    let away = Point::new(10.0, 480.0);
    assert_eq!(tap(&mut c, away), [selected(None)]);
    assert!(c.selected_pattern().is_none());
}

#[test]
fn escape_and_a_picked_drawing_let_go_of_the_pattern() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let at = label_center(&c);
    tap(&mut c, at);
    let escape = Key {
        code: "Escape".into(),
        modifiers: Modifiers::default(),
        repeat: false,
    };
    assert_eq!(c.key(&escape).events, [selected(None)]);
    assert!(c.key(&escape).events.is_empty());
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
fn a_plugin_that_takes_clicks_leaves_the_pattern_its_label() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let line = {
        let frame = c.frame();
        let [a, b] = held(&c).placed_patterns(&c, &frame)[0].lines[0];
        Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
    };
    assert!(matches!(told(&tap(&mut c, line))[..], [Some(_)]));
    c.clear_pattern();
    let mut c = c.with(Clicks);
    assert!(matches!(
        tap(&mut c, line).as_slice(),
        [ChartEvent::Changed("clicks")]
    ));
    let at = label_center(&c);
    assert!(matches!(told(&tap(&mut c, at))[..], [Some(_)]));
}

#[test]
fn a_selected_pattern_reports_its_breakout_when_the_bar_closes() {
    let mut c = chart(forming(), true);
    c.set_patterns(&MEDIUM, 1);
    let at = label_center(&c);
    tap(&mut c, at);
    assert_eq!(c.take_pattern_change(), None);
    let last = c.bars().last().unwrap().time;
    assert_eq!(c.tick(last + 1_000, 101.0, 1.0), TickEffect::Updated);
    assert_eq!(
        c.take_pattern_change(),
        None,
        "the forming bar moves nothing"
    );
    assert_eq!(c.tick(last + MIN, 101.0, 1.0), TickEffect::Opened);
    let moved = c.take_pattern_change().flatten().unwrap();
    assert_eq!(moved.stage, Stage::Breakout);
    assert_eq!(moved.direction, Some(Direction::Down));
    assert_eq!(c.take_pattern_change(), None);
}

#[test]
fn a_focused_pattern_comes_on_screen_whatever_its_quality() {
    let mut long = forming();
    let tail: Vec<Bar> = (0..600)
        .map(|i| Bar {
            time: OPEN + (58 + i) * MIN,
            ..bars(&[(0, 92.0), (1, 92.0)])[0]
        })
        .collect();
    long.extend(tail);
    let mut c = chart(long, false);
    c.set_patterns(&MEDIUM, 1);
    let id = {
        let scan = held(&c).scan.as_ref().unwrap();
        scan.shown((0, 100), 1, 50)
            .iter()
            .find(|p| p.kind.name() == "double_top")
            .unwrap()
            .id
    };
    c.set_patterns(&MEDIUM, 10);
    assert!(!names_a_top(&texts(&c, Layer::Full)));
    assert!(c.focus_pattern(id));
    assert_eq!(c.selected_pattern().unwrap().id, id);
    assert!(names_a_top(&texts(&c, Layer::Full)));
    let (from, to) = c.frame().visible.unwrap();
    assert!(from <= 20 && to >= 50, "{from}..{to}");
    assert!(!c.focus_pattern(1));
}

#[test]
fn labels_never_cover_each_other_or_leave_the_plot() {
    let c = chart(forming(), false);
    let foot = legend_foot(&c);
    let room = Rect::new(0.0, foot, 400.0, 300.0 - foot);
    let mut scan = PatternScan::new(&MEDIUM, false);
    scan.run(c.bars().as_slice());
    let p = scan.shown((0, 100), 1, 5)[0];
    let swings = [Point::new(100.0, 40.0), Point::new(200.0, 40.0)];
    let mut taken: Vec<Rect> = Vec::new();
    for _ in 0..3 {
        let text = ("Double top 7 forming", 11.0);
        let r = label_rect(p, text, &swings, &[], room, &taken);
        assert!(room.contains(Point::new(r.x, r.y)), "clear of the legend");
        assert!(taken.iter().all(|t| r.y >= t.bottom() || r.bottom() <= t.y));
        taken.push(r);
    }
}

#[test]
fn patterns_follow_the_bars_with_the_axis_on_the_left_and_the_scale_inverted() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let before = held(&c).placed_patterns(&c, &c.frame())[0].swings[0];
    let mut look = c.look().clone();
    look.axis.left = true;
    look.axis.inverted = true;
    c.set_look(look);
    let frame = c.frame();
    let after = held(&c).placed_patterns(&c, &frame)[0].swings[0];
    assert!((after.x - before.x - frame.layout.plot.x).abs() <= 1.0);
    assert!(frame.layout.plot.x > 0.0 && after.y > before.y);
    let at = label_center(&c);
    tap(&mut c, at);
    assert!(c.selected_pattern().is_some());
}

#[test]
fn a_forming_swing_is_dashed() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let mut p = Recorder::default();
    c.render_layer(&mut p, Layer::Overlay);
    let dashed = p
        .ops
        .iter()
        .filter(|op| matches!(op, Op::Stroke(_, s) if s.dash == Dash::Dashed))
        .count();
    assert_eq!(dashed, 1);
}

#[test]
fn a_finger_reaches_further_than_a_mouse_and_the_mouse_sees_a_hand() {
    let mut c = chart(forming(), false);
    c.set_patterns(&MEDIUM, 1);
    let at = label_center(&c);
    c.pointer(point(PointerKind::Move, at));
    assert_eq!(c.cursor(), Cursor::Press);
    c.pointer(point(PointerKind::Move, Point::new(10.0, 480.0)));
    assert_eq!(c.cursor(), Cursor::Cross);

    let beside = {
        let [a, b] = held(&c).placed_patterns(&c, &c.frame())[0].lines[0];
        Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0 + 9.0)
    };
    assert!(tap(&mut c, beside).is_empty(), "9 px is far for a mouse");
    let finger = |kind| Pointer {
        device: PointerType::Touch,
        ..point(kind, beside)
    };
    c.pointer(finger(PointerKind::Down));
    let events = c.pointer(finger(PointerKind::Up)).events;
    assert!(matches!(told(&events)[..], [Some(_)]));
}

#[test]
fn a_pattern_moves_with_the_candles_on_a_pan() {
    let mut c = chart(forming(), false);
    c.set_device_scale(1.5);
    c.set_patterns(&MEDIUM, 1);
    let offset = |c: &Chart| {
        let frame = c.frame();
        let placed = &held(c).placed_patterns(c, &frame)[0];
        let first = placed.pattern.pivots[0].index as usize;
        placed.swings[0].x - c.bar_x(&frame, first)
    };
    let before = offset(&c);
    c.pointer(point(PointerKind::Down, Point::new(10.0, 480.0)));
    for x in [15.3, 17.0, 57.1] {
        c.pointer(point(PointerKind::Move, Point::new(x, 480.0)));
        assert!((offset(&c) - before).abs() < 1e-9, "at {x} px");
    }
}
