use super::*;
use crate::bars::Bar;
use crate::chart::{Cursor, Layer, PointerKind};
use crate::paint::Recorder;
use crate::plugin::{Hooks, Plugin};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

struct TwoPanes;

impl Plugin for TwoPanes {
    fn id(&self) -> &'static str {
        "two-panes"
    }

    fn hooks(&self) -> Hooks {
        Hooks::PANES
    }

    fn panes<'a>(&'a self, out: &mut Vec<&'a str>) {
        out.extend(["a", "b"]);
    }

    fn pane_range(&self, _: &str, (from, to): (usize, usize)) -> Option<(f64, f64)> {
        Some((from as f64, to as f64 + 1.0))
    }
}

fn chart() -> Chart {
    let bars = (0..120)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.3).sin() * 20.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open: mid - 2.0,
                high: mid + 5.0,
                low: mid - 5.0,
                close: mid + 2.0,
                volume: 10.0,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(TwoPanes);
    c.resize(800.0, 522.0);
    c.load(bars, true);
    c
}

fn press(kind: PointerKind, device: PointerType, x: f64, y: f64) -> Pointer {
    Pointer {
        kind,
        id: 1,
        device,
        at: Point::new(x, y),
    }
}

fn drag(c: &mut Chart, from: f64, to: f64) -> Response {
    c.pointer(press(PointerKind::Down, PointerType::Mouse, 300.0, from));
    assert_eq!(c.cursor(), Cursor::Rows, "the press takes the divider");
    c.pointer(press(PointerKind::Move, PointerType::Mouse, 300.0, to));
    c.pointer(press(PointerKind::Up, PointerType::Mouse, 300.0, to))
}

fn heights(c: &Chart) -> (f64, Vec<f64>) {
    let l = c.layout();
    (
        l.plot.height,
        l.panes.iter().map(|(_, r)| r.height).collect(),
    )
}

#[test]
fn default_heights_hold_until_a_share_is_stored() {
    let mut c = chart();
    assert_eq!(heights(&c), (300.0, vec![100.0, 100.0]));
    c.set_pane_share("b", Some(0.3));
    assert_eq!(heights(&c), (250.0, vec![100.0, 150.0]));
    assert_eq!(c.pane_share("b"), Some(0.3));
    c.set_pane_share("b", Some(5.0));
    assert_eq!(c.pane_share("b"), Some(0.9));
    c.set_pane_share("b", None);
    c.set_pane_share("a", Some(0.9));
    let (plot, panes) = heights(&c);
    assert!(
        plot >= MIN_PLOT_PX,
        "the price pane keeps its least height: {plot}"
    );
    assert!(panes[0] > panes[1]);
    c.set_pane_share("a", None);
    c.set_pane_share("b", Some(f64::NAN));
    assert_eq!(heights(&c), (300.0, vec![100.0, 100.0]));
}

#[test]
fn dragging_the_first_divider_moves_height_from_the_price_pane() {
    let mut c = chart();
    let up = drag(&mut c, 301.0, 251.0);
    assert_eq!(up.events, vec![ChartEvent::PanesResized]);
    assert_eq!(heights(&c), (250.0, vec![150.0, 100.0]));
    // Far past the least heights the drag stops at them
    drag(&mut c, 251.0, 0.0);
    assert_eq!(heights(&c).0, MIN_PLOT_PX);
    drag(&mut c, MIN_PLOT_PX, 500.0);
    assert_eq!(heights(&c).1[0], MIN_PANE_PX);
}

#[test]
fn dragging_between_two_panes_keeps_their_sum() {
    let mut c = chart();
    drag(&mut c, 400.0, 430.0);
    assert_eq!(heights(&c), (300.0, vec![130.0, 70.0]));
    let same = drag(&mut c, 430.0, 430.0);
    assert!(same.events.is_empty(), "no change, no event");
}

#[test]
fn a_cancel_restores_and_a_press_elsewhere_pans() {
    let mut c = chart();
    c.pointer(press(PointerKind::Down, PointerType::Touch, 300.0, 308.0));
    c.pointer(press(PointerKind::Move, PointerType::Touch, 300.0, 200.0));
    assert_ne!(heights(&c).0, 300.0);
    c.pointer(press(PointerKind::Cancel, PointerType::Touch, 300.0, 200.0));
    assert_eq!(heights(&c), (300.0, vec![100.0, 100.0]));
    c.pointer(press(PointerKind::Down, PointerType::Mouse, 300.0, 150.0));
    assert_eq!(c.cursor(), Cursor::Cross);
    assert!(matches!(c.gesture, Gesture::Pan { .. }));
    c.pointer(press(PointerKind::Up, PointerType::Mouse, 300.0, 150.0));
    c.pointer(press(PointerKind::Move, PointerType::Mouse, 300.0, 402.0));
    assert_eq!(c.cursor(), Cursor::Rows);
    c.pointer(press(PointerKind::Move, PointerType::Mouse, 780.0, 400.0));
    assert_eq!(c.cursor(), Cursor::Cross, "beside a pane nothing moves");
}

#[test]
fn resized_panes_change_the_base_key_and_draw_in_layers() {
    let mut c = chart();
    let key = c.base_key(&c.frame());
    drag(&mut c, 301.0, 260.0);
    assert_ne!(c.base_key(&c.frame()), key);
    let mut full = Recorder::default();
    c.render(&mut full);
    let mut parts = Recorder::default();
    c.render_layer(&mut parts, Layer::Body);
    c.render_layer(&mut parts, Layer::Pointer);
    assert_eq!(full.ops, parts.ops);
}
