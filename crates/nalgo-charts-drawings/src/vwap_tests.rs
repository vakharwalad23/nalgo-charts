use super::*;
use crate::support::held;
use crate::{DrawingPoint, DrawingStyle};
use crate::{Drawings, DrawingsChart};
use nalgo_charts_core::chart::{Layer, PointerKind};
use nalgo_charts_core::paint::{Op, Recorder};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart(volume: fn(usize) -> f64) -> Chart {
    let mut c = Chart::new("1m", MIN).with(Drawings::default());
    c.resize(900.0, 500.0);
    let bars = (0..60)
        .map(|i| {
            let mid = 100.0 + (i % 7) as f64;
            Bar {
                time: OPEN + i as i64 * MIN,
                open: mid,
                high: mid + 2.0,
                low: mid - 1.0,
                close: mid,
                volume: volume(i),
            }
        })
        .collect();
    c.load(bars, true);
    c.set_drawings(vec![SavedDrawing {
        id: "v".into(),
        tool: DrawingTool::AnchoredVwap,
        points: vec![DrawingPoint {
            timestamp: OPEN + 20 * MIN,
            value: 50.0,
        }],
        text: None,
        style: DrawingStyle::default(),
        locked: false,
    }]);
    c
}

fn expected(c: &Chart, upto: usize, weight: impl Fn(&Bar) -> f64) -> f64 {
    let bars = &c.bars().as_slice()[20..=upto];
    let paid: f64 = bars.iter().map(|b| typical(b) * weight(b)).sum();
    paid / bars.iter().map(weight).sum::<f64>()
}

#[test]
fn the_average_weighs_each_bar_by_its_volume_from_the_anchor() {
    let c = chart(|i| 1.0 + (i % 5) as f64);
    let frame = c.frame();
    let trail = held(&c).vwap_trail(&c, &frame, &c.drawings()[0]);
    assert_eq!(trail.len(), 39, "every closed bar from the anchor");
    let first = frame.price.value_at(trail[0].y);
    assert!((first - typical(c.bars().get(20).unwrap())).abs() < 1e-9);
    let last = frame.price.value_at(trail[38].y);
    assert!((last - expected(&c, 58, |b| b.volume)).abs() < 1e-9);
}

#[test]
fn without_volume_every_bar_counts_alike() {
    let c = chart(|_| 0.0);
    let frame = c.frame();
    let trail = held(&c).vwap_trail(&c, &frame, &c.drawings()[0]);
    let last = frame.price.value_at(trail[38].y);
    assert!((last - expected(&c, 58, |_| 1.0)).abs() < 1e-9);
}

#[test]
fn a_trade_moves_only_the_last_part_and_the_cached_layers_hold() {
    let mut c = chart(|_| 10.0);
    // Volume bars rescale to the tallest one, which the trade below makes taller
    c.settings.volume = false;
    let drawn = |c: &Chart, layer| {
        let mut r = Recorder::default();
        c.render_with(&mut r, &mut c.frame(), layer);
        r.ops
    };
    let (key, overlay) = (c.base_key(&c.frame()), drawn(&c, Layer::Overlay));
    let tail = |c: &Chart| {
        drawn(c, Layer::Top)
            .into_iter()
            .find_map(|op| match op {
                Op::Stroke(points, s) if s.color == c.theme.accent => Some(points),
                _ => None,
            })
            .unwrap()
    };
    let before = tail(&c);
    c.tick(OPEN + 59 * MIN + 5, 104.0, 500.0);
    assert_eq!(c.base_key(&c.frame()), key);
    assert_eq!(drawn(&c, Layer::Overlay), overlay);
    let after = tail(&c);
    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
}

#[test]
fn the_anchor_sits_on_the_line_and_drags_along_the_bars() {
    let mut c = chart(|_| 10.0);
    let at = held(&c).drawing_pixels(&c, &c.frame(), &c.drawings()[0])[0];
    let mouse = |c: &mut Chart, kind, at| {
        c.pointer(nalgo_charts_core::chart::Pointer {
            kind,
            id: 1,
            device: nalgo_charts_core::chart::PointerType::Mouse,
            at,
        });
    };
    mouse(&mut c, PointerKind::Down, at);
    mouse(&mut c, PointerKind::Up, at);
    assert_eq!(c.selected_drawing(), Some("v"));
    let to = Point::new(at.x + 5.0 * c.view().bar_space(), at.y + 40.0);
    for (kind, at) in [
        (PointerKind::Down, at),
        (PointerKind::Move, to),
        (PointerKind::Up, to),
    ] {
        mouse(&mut c, kind, at);
    }
    let moved = (c.drawings()[0].points[0].timestamp - OPEN) / MIN;
    assert!((24..=25).contains(&moved), "{moved}");
}
