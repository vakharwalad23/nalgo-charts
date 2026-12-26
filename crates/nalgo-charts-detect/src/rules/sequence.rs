//! Patterns defined on a sequence of pivots (Lo, Mamaysky and Wang 2000): double and triple
//! tops and bottoms, head and shoulders, rectangles.

use super::{Candidate, Ctx};
use crate::kind::{Expected, PatternKind};
use crate::line::Line;
use crate::pivots::Pivot;
use crate::settings::{DOUBLE_DEPTH_ATR, EQUAL_ATR, EQUAL_PCT, HEAD_ATR, RECTANGLE_PCT};

/// Share of the equality tolerance two prices use, when they are equal.
fn equal(a: f64, b: f64, atr: f64) -> Option<f64> {
    let tol = (EQUAL_PCT / 100.0 * (a + b) / 2.0)
        .abs()
        .min(EQUAL_ATR * atr);
    let d = (a - b).abs();
    (d <= tol).then(|| if tol > 0.0 { d / tol } else { 0.0 })
}

fn alternates(w: &[Pivot], first_high: bool) -> bool {
    w.iter()
        .enumerate()
        .all(|(i, p)| p.high == (first_high == (i % 2 == 0)))
}

pub(super) fn find(ctx: &Ctx<'_>, found: &mut Vec<Candidate>) {
    for top in [true, false] {
        double(ctx, top, found);
        five(ctx, top, found);
    }
    rectangle(ctx, found);
}

fn base(kind: PatternKind, pivots: &[Pivot], expected: Expected) -> Candidate {
    Candidate {
        kind,
        pivots: pivots.to_vec(),
        upper: None,
        lower: None,
        invalid_above: None,
        invalid_below: None,
        height: 0.0,
        expected,
        apex: None,
        fit: 0.0,
        extra: 0,
    }
}

// Sign that turns a top into a bottom: prices of a bottom are mirrored before the tests
fn s(top: bool) -> f64 {
    if top { 1.0 } else { -1.0 }
}

fn double(ctx: &Ctx<'_>, top: bool, found: &mut Vec<Candidate>) {
    let Some(w) = ctx.last(3) else { return };
    if !alternates(w, top) {
        return;
    }
    let (a, b, c) = (w[0], w[1], w[2]);
    let Some(share) = equal(a.price, c.price, ctx.atr) else {
        return;
    };
    if c.index - a.index < ctx.options.min_separation() {
        return;
    }
    let k = s(top);
    let extreme = k * (k * a.price).max(k * c.price);
    let inner = k * (k * a.price).min(k * c.price);
    if k * (inner - b.price) < DOUBLE_DEPTH_ATR * ctx.atr {
        return;
    }
    let (kind, expected) = if top {
        (PatternKind::DoubleTop, Expected::Down)
    } else {
        (PatternKind::DoubleBottom, Expected::Up)
    };
    let mut c = base(kind, w, expected);
    let neckline = Line::flat(b.index as f64, b.price);
    if top {
        c.lower = Some(neckline);
        c.invalid_above = Some(extreme);
    } else {
        c.upper = Some(neckline);
        c.invalid_below = Some(extreme);
    }
    c.height = (extreme - b.price).abs();
    c.fit = share;
    found.push(c);
}

// Triple tops and head and shoulders share five alternating pivots
fn five(ctx: &Ctx<'_>, top: bool, found: &mut Vec<Candidate>) {
    let Some(w) = ctx.last(5) else { return };
    if !alternates(w, top) {
        return;
    }
    let k = s(top);
    let (p1, p2, p3, p4, p5) = (w[0], w[1], w[2], w[3], w[4]);
    let lows_equal = equal(p2.price, p4.price, ctx.atr);
    let head = k * (p3.price - p1.price) >= HEAD_ATR * ctx.atr
        && k * (p3.price - p5.price) >= HEAD_ATR * ctx.atr;
    if head {
        let (Some(sh), Some(nl)) = (equal(p1.price, p5.price, ctx.atr), lows_equal) else {
            return;
        };
        let Some(neckline) =
            Line::through((p2.index as f64, p2.price), (p4.index as f64, p4.price))
        else {
            return;
        };
        let (kind, expected) = if top {
            (PatternKind::HeadAndShoulders, Expected::Down)
        } else {
            (PatternKind::InverseHeadAndShoulders, Expected::Up)
        };
        let mut c = base(kind, w, expected);
        if top {
            c.lower = Some(neckline);
            c.invalid_above = Some(p3.price);
        } else {
            c.upper = Some(neckline);
            c.invalid_below = Some(p3.price);
        }
        c.height = (p3.price - neckline.at(p3.index as f64)).abs();
        c.fit = sh.max(nl);
        found.push(c);
        return;
    }
    let tops = [p1.price, p3.price, p5.price];
    let shares = [
        equal(tops[0], tops[1], ctx.atr),
        equal(tops[1], tops[2], ctx.atr),
        equal(tops[0], tops[2], ctx.atr),
        lows_equal,
    ];
    if shares.iter().any(Option::is_none) {
        return;
    }
    let share = shares.iter().flatten().copied().fold(0.0, f64::max);
    let extreme = k * tops.iter().map(|t| k * t).fold(f64::MIN, f64::max);
    let neck = k * (k * p2.price).min(k * p4.price);
    let (kind, expected) = if top {
        (PatternKind::TripleTop, Expected::Down)
    } else {
        (PatternKind::TripleBottom, Expected::Up)
    };
    let mut c = base(kind, w, expected);
    let neckline = Line::flat(p2.index as f64, neck);
    if top {
        c.lower = Some(neckline);
        c.invalid_above = Some(extreme);
    } else {
        c.upper = Some(neckline);
        c.invalid_below = Some(extreme);
    }
    c.height = (extreme - neck).abs();
    c.fit = share;
    found.push(c);
}

fn rectangle(ctx: &Ctx<'_>, found: &mut Vec<Candidate>) {
    for n in [6, 5, 4] {
        let Some(w) = ctx.last(n) else { continue };
        let tops: Vec<f64> = w.iter().filter(|p| p.high).map(|p| p.price).collect();
        let bottoms: Vec<f64> = w.iter().filter(|p| !p.high).map(|p| p.price).collect();
        let Some((top, top_share)) = level(&tops, ctx.atr) else {
            continue;
        };
        let Some((bottom, bottom_share)) = level(&bottoms, ctx.atr) else {
            continue;
        };
        let lowest_top = tops.iter().copied().fold(f64::MAX, f64::min);
        let highest_bottom = bottoms.iter().copied().fold(f64::MIN, f64::max);
        if lowest_top <= highest_bottom || top - bottom < EQUAL_ATR * ctx.atr {
            continue;
        }
        let first = w[0].index as f64;
        let mut c = base(PatternKind::Rectangle, w, Expected::Either);
        c.upper = Some(Line::flat(first, top));
        c.lower = Some(Line::flat(first, bottom));
        c.height = top - bottom;
        c.fit = top_share.max(bottom_share);
        c.extra = n - 4;
        found.push(c);
        return;
    }
}

/// The average of two or more prices within `RECTANGLE_PCT` of it (and within `EQUAL_ATR`, so
/// intraday boxes stay tight), and the share used.
fn level(prices: &[f64], atr: f64) -> Option<(f64, f64)> {
    if prices.len() < 2 {
        return None;
    }
    let mean = prices.iter().sum::<f64>() / prices.len() as f64;
    let tol = (RECTANGLE_PCT / 100.0 * mean.abs()).min(EQUAL_ATR * atr);
    let worst = prices.iter().map(|p| (p - mean).abs()).fold(0.0, f64::max);
    (worst <= tol).then(|| (mean, if tol > 0.0 { worst / tol } else { 0.0 }))
}
