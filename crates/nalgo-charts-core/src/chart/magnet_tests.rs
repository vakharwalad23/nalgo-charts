use super::*;
use crate::bars::Bar;
use crate::chart::{ChartType, Pointer, PointerKind, PointerType};
use crate::drawings::DrawingTool;
use crate::paint::{Op, Recorder};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..200)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.2).sin() * 30.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open: mid - 4.0,
                high: mid + 10.0,
                low: mid - 10.0,
                close: mid + 4.0,
                volume: 100.0,
            }
        })
        .collect();
    let mut c = Chart::new("1m", MIN);
    c.resize(800.0, 500.0);
    c.load(bars, true);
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

// Bar index and pixel x of the bar under x = 400, and its high's row
fn bar_under(c: &Chart) -> (i64, f64, Bar) {
    let frame = c.frame();
    let i = c.bar_at(&frame, 400.0);
    let bar = *c.bars.get(usize::try_from(i).unwrap()).unwrap();
    (i, 400.0, bar)
}

#[test]
fn strong_always_snaps_and_weak_only_nearby() {
    let mut c = chart();
    let frame = c.frame();
    let (i, _, bar) = bar_under(&c);
    let near = frame.price.y_of(bar.high) + 5.0;
    let far = frame.price.y_of(bar.high) - 60.0;
    assert_eq!(c.snapped_value(&frame, i, near), frame.price.value_at(near));
    c.settings.magnet = Magnet::Strong;
    assert_eq!(c.snapped_value(&frame, i, near), bar.high);
    assert_eq!(c.snapped_value(&frame, i, far), bar.high);
    c.settings.magnet = Magnet::Weak;
    assert_eq!(c.snapped_value(&frame, i, near), bar.high);
    assert_eq!(c.snapped_value(&frame, i, far), frame.price.value_at(far));
    assert_eq!(
        c.snapped_value(&frame, -5, near),
        frame.price.value_at(near)
    );
}

#[test]
fn line_types_snap_to_the_close_and_heikin_ashi_to_its_own_bar() {
    let mut c = chart();
    c.settings.magnet = Magnet::Strong;
    let (i, _, bar) = bar_under(&c);
    c.settings.chart_type = ChartType::Line;
    let frame = c.frame();
    let y = frame.price.y_of(bar.high);
    assert_eq!(c.snapped_value(&frame, i, y), bar.close);
    c.settings.chart_type = ChartType::HeikinAshi;
    let frame = c.frame();
    let ha = crate::heikin_ashi::heikin_ashi(c.bars.as_slice());
    let ha_bar = ha[usize::try_from(i).unwrap()];
    let y = frame.price.y_of(ha_bar.low);
    assert_eq!(c.snapped_value(&frame, i, y), ha_bar.low);
}

#[test]
fn a_placed_segment_lands_on_the_wicks_and_the_crosshair_follows() {
    let mut c = chart();
    c.settings.magnet = Magnet::Strong;
    let frame = c.frame();
    let (_, x, bar) = bar_under(&c);
    let y = frame.price.y_of(bar.high) - 3.0;
    c.set_tool(Some(DrawingTool::Segment));
    for (px, py) in [(x, y), (x + 100.0, 120.0)] {
        c.pointer(mouse(PointerKind::Down, px, py));
        c.pointer(mouse(PointerKind::Up, px, py));
    }
    let points = &c.drawings()[0].points;
    assert_eq!(points[0].value, bar.high);
    c.pointer(mouse(PointerKind::Move, x, y));
    let mut r = Recorder::default();
    let frame = c.render(&mut r);
    let snapped = frame.price.y_of(bar.high);
    let row = |op: &Op| {
        matches!(op, Op::Stroke(pts, s) if pts.len() == 2
        && pts[0].x == 0.0 && pts[0].y == snapped && pts[1].y == snapped && s.dash == crate::paint::Dash::Dashed)
    };
    assert!(r.ops.iter().any(row), "the crosshair line sits on the high");
}

#[test]
fn indicator_panes_and_the_axes_never_snap() {
    let mut c = chart();
    c.settings.magnet = Magnet::Strong;
    let frame = c.frame();
    let outside = Point::new(400.0, frame.layout.plot.bottom() + 5.0);
    assert_eq!(c.crosshair_row(&frame, 10, outside), outside.y);
}
