use super::*;
use crate::bars::Bar;
use crate::settings::Scale;

fn piv(index: u64, price: f64, high: bool) -> Pivot {
    Pivot {
        index,
        time: index as i64 * 60_000,
        price,
        high,
    }
}

fn recent(n: u64, close: impl Fn(u64) -> f64) -> Recent {
    let mut r = Recent::default();
    for i in 0..n {
        let c = close(i);
        r.push(
            i,
            Bar {
                time: i as i64 * 60_000,
                open: c,
                high: c + 0.1,
                low: c - 0.1,
                close: c,
                volume: 0.0,
            },
        );
    }
    r
}

fn kinds(pivots: &[Pivot], bars: &Recent) -> Vec<PatternKind> {
    let options = Options::new(Scale::Medium);
    let ctx = Ctx {
        pivots,
        bars,
        atr: 1.0,
        options: &options,
        kinds: KindSet::ALL,
    };
    find(&ctx).into_iter().map(|c| c.kind).collect()
}

fn flat(price: f64) -> Recent {
    recent(60, |_| price)
}

#[test]
fn a_double_top_needs_equal_tops_spacing_and_depth() {
    let bars = flat(107.0);
    let top = [
        piv(0, 110.0, true),
        piv(15, 105.0, false),
        piv(30, 110.5, true),
    ];
    assert!(kinds(&top, &bars).contains(&PatternKind::DoubleTop));
    let apart = [top[0], top[1], piv(30, 111.2, true)];
    assert!(!kinds(&apart, &bars).contains(&PatternKind::DoubleTop));
    let close = [top[0], piv(4, 105.0, false), piv(8, 110.5, true)];
    assert!(!kinds(&close, &bars).contains(&PatternKind::DoubleTop));
    let shallow = [top[0], piv(15, 108.5, false), top[2]];
    assert!(!kinds(&shallow, &bars).contains(&PatternKind::DoubleTop));
    let bottom = [
        piv(0, 100.0, false),
        piv(15, 105.0, true),
        piv(30, 100.4, false),
    ];
    assert!(kinds(&bottom, &bars).contains(&PatternKind::DoubleBottom));
}

#[test]
fn a_head_stands_above_its_shoulders_else_three_tops() {
    let bars = flat(107.0);
    let hs = [
        piv(0, 110.0, true),
        piv(10, 105.0, false),
        piv(20, 114.0, true),
        piv(30, 105.5, false),
        piv(40, 110.4, true),
    ];
    let found = kinds(&hs, &bars);
    assert!(found.contains(&PatternKind::HeadAndShoulders), "{found:?}");
    assert!(!found.contains(&PatternKind::TripleTop));
    let uneven = [hs[0], hs[1], hs[2], hs[3], piv(40, 111.5, true)];
    assert!(!kinds(&uneven, &bars).contains(&PatternKind::HeadAndShoulders));
    let triple = [
        piv(0, 110.0, true),
        piv(10, 105.0, false),
        piv(20, 110.5, true),
        piv(30, 105.2, false),
        piv(40, 110.2, true),
    ];
    assert!(kinds(&triple, &bars).contains(&PatternKind::TripleTop));
    let inverse: Vec<Pivot> = hs
        .iter()
        .map(|p| piv(p.index, 220.0 - p.price, !p.high))
        .collect();
    assert!(kinds(&inverse, &bars).contains(&PatternKind::InverseHeadAndShoulders));
}

#[test]
fn a_rectangle_keeps_tops_and_bottoms_level() {
    let bars = flat(105.0);
    let rect = [
        piv(0, 110.0, true),
        piv(10, 100.0, false),
        piv(20, 110.5, true),
        piv(30, 100.4, false),
    ];
    assert!(kinds(&rect, &bars).contains(&PatternKind::Rectangle));
    let loose = [rect[0], rect[1], piv(20, 112.0, true), rect[3]];
    assert!(!kinds(&loose, &bars).contains(&PatternKind::Rectangle));
}

fn lined(highs: [(u64, f64); 3], lows: [(u64, f64); 2]) -> (Vec<Pivot>, Recent) {
    let pivots = vec![
        piv(highs[0].0, highs[0].1, true),
        piv(lows[0].0, lows[0].1, false),
        piv(highs[1].0, highs[1].1, true),
        piv(lows[1].0, lows[1].1, false),
        piv(highs[2].0, highs[2].1, true),
    ];
    let pts =
        |v: &[(u64, f64)]| -> Vec<(f64, f64)> { v.iter().map(|(i, p)| (*i as f64, *p)).collect() };
    let upper = Line::fit(&pts(&highs)).unwrap();
    let lower = Line::fit(&pts(&lows)).unwrap();
    let bars = recent(60, |i| (upper.at(i as f64) + lower.at(i as f64)) / 2.0);
    (pivots, bars)
}

#[test]
fn two_lines_name_triangles_wedges_and_channels() {
    let cases = [
        (
            [(0, 110.0), (20, 110.0), (40, 110.0)],
            [(10, 100.0), (30, 104.0)],
            PatternKind::AscendingTriangle,
        ),
        (
            [(0, 110.0), (20, 106.0), (40, 102.0)],
            [(10, 98.0), (30, 98.0)],
            PatternKind::DescendingTriangle,
        ),
        (
            [(0, 110.0), (20, 108.0), (40, 106.0)],
            [(10, 100.0), (30, 102.0)],
            PatternKind::SymmetricTriangle,
        ),
        (
            [(0, 104.0), (20, 106.0), (40, 108.0)],
            [(10, 100.0), (30, 98.0)],
            PatternKind::BroadeningTriangle,
        ),
        (
            [(0, 110.0), (20, 112.0), (40, 114.0)],
            [(10, 100.0), (30, 106.0)],
            PatternKind::RisingWedge,
        ),
        (
            [(0, 114.0), (20, 108.0), (40, 102.0)],
            [(10, 100.0), (30, 98.0)],
            PatternKind::FallingWedge,
        ),
        (
            [(0, 110.0), (20, 112.0), (40, 114.0)],
            [(10, 100.0), (30, 102.0)],
            PatternKind::AscendingChannel,
        ),
        (
            [(0, 114.0), (20, 112.0), (40, 110.0)],
            [(10, 103.0), (30, 101.0)],
            PatternKind::DescendingChannel,
        ),
    ];
    for (highs, lows, kind) in cases {
        let (pivots, bars) = lined(highs, lows);
        let found = kinds(&pivots, &bars);
        assert!(found.contains(&kind), "{kind:?} not in {found:?}");
    }
}

#[test]
fn a_pivot_off_its_line_or_a_close_through_it_spoils_the_fit() {
    let (mut pivots, bars) = lined(
        [(0, 110.0), (20, 110.0), (40, 110.0)],
        [(10, 100.0), (30, 104.0)],
    );
    pivots[2].price = 111.0;
    assert!(!kinds(&pivots, &bars).contains(&PatternKind::AscendingTriangle));
    let (pivots, _) = lined(
        [(0, 110.0), (20, 110.0), (40, 110.0)],
        [(10, 100.0), (30, 104.0)],
    );
    let through = recent(60, |i| if i == 25 { 111.0 } else { 106.0 });
    assert!(!kinds(&pivots, &through).contains(&PatternKind::AscendingTriangle));
}

#[test]
fn a_flag_needs_a_pole_and_a_shallow_pause() {
    let pole = |i: u64| {
        if i <= 15 {
            90.0 + i as f64 * 20.0 / 15.0
        } else {
            107.5
        }
    };
    let bars = recent(40, pole);
    let flag = [
        piv(15, 110.0, true),
        piv(20, 106.0, false),
        piv(25, 109.0, true),
        piv(30, 105.0, false),
    ];
    let found = kinds(&flag, &bars);
    assert!(found.contains(&PatternKind::BullFlag), "{found:?}");
    let no_pole = recent(40, |_| 107.5);
    assert!(!kinds(&flag, &no_pole).contains(&PatternKind::BullFlag));
    let deep = [flag[0], flag[1], flag[2], piv(30, 99.0, false)];
    assert!(!kinds(&deep, &bars).contains(&PatternKind::BullFlag));
    let pennant = [
        piv(15, 110.0, true),
        piv(20, 104.0, false),
        piv(25, 109.0, true),
        piv(30, 105.0, false),
    ];
    assert!(kinds(&pennant, &bars).contains(&PatternKind::BullPennant));
}
