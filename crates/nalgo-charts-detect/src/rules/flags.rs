//! Flags and pennants: a sharp pole, then a short pause that gives back less than half of it.

use super::{Candidate, Ctx, fit_lines, parallel};
use crate::kind::{Expected, PatternKind};
use crate::pivots::Pivot;
use crate::settings::{FLAG_BARS, FLAG_RETRACE, PENNANT_BARS, POLE_ATR, POLE_BARS};

pub(super) fn find(ctx: &Ctx<'_>, found: &mut Vec<Candidate>) {
    for n in [5, 4] {
        let Some(w) = ctx.last(n) else { continue };
        if let Some(c) = pause(ctx, w) {
            found.push(c);
            return;
        }
    }
}

// The pole runs from the farthest price within `POLE_BARS` before the pause's first pivot
fn pole(ctx: &Ctx<'_>, top: &Pivot) -> Option<f64> {
    let from = top.index.checked_sub(POLE_BARS)?;
    if !ctx.bars.holds(from) {
        return None;
    }
    let bars = ctx.bars.span(from, top.index.checked_sub(1)?);
    let length = if top.high {
        top.price - bars.map(|k| k.bar.low).fold(f64::MAX, f64::min)
    } else {
        bars.map(|k| k.bar.high).fold(f64::MIN, f64::max) - top.price
    };
    (length >= POLE_ATR * ctx.atr).then_some(length)
}

fn pause(ctx: &Ctx<'_>, w: &[Pivot]) -> Option<Candidate> {
    let first = w.first()?;
    let last = w.last()?;
    let bull = first.high;
    let length = pole(ctx, first)?;
    let span = last.index - first.index;
    // The pause gives back under half the pole
    let retrace = if bull {
        first.price - w.iter().map(|p| p.price).fold(f64::MAX, f64::min)
    } else {
        w.iter().map(|p| p.price).fold(f64::MIN, f64::max) - first.price
    };
    if retrace >= FLAG_RETRACE * length {
        return None;
    }
    let f = fit_lines(ctx, w)?;
    let (su, sl) = (f.upper.slope, f.lower.slope);
    let in_range = |(lo, hi): (u64, u64)| span >= lo && span <= hi;
    let against = if bull {
        su <= 0.0 && sl <= 0.0
    } else {
        su >= 0.0 && sl >= 0.0
    };
    let kind = if parallel(&f.upper, &f.lower) && against && in_range(FLAG_BARS) {
        if bull {
            PatternKind::BullFlag
        } else {
            PatternKind::BearFlag
        }
    } else if su < 0.0 && sl > 0.0 && in_range(PENNANT_BARS) {
        if bull {
            PatternKind::BullPennant
        } else {
            PatternKind::BearPennant
        }
    } else {
        return None;
    };
    let x1 = last.index as f64;
    Some(Candidate {
        kind,
        pivots: w.to_vec(),
        upper: Some(f.upper),
        lower: Some(f.lower),
        invalid_above: None,
        invalid_below: None,
        height: length,
        expected: if bull { Expected::Up } else { Expected::Down },
        apex: f.upper.meets(&f.lower).filter(|a| *a > x1 && su < sl),
        fit: f.fit,
        extra: w.len() - 4,
    })
}
