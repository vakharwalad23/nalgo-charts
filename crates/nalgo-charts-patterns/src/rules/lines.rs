//! Patterns of two lines through the highs and the lows of 5 or 6 pivots: triangles, wedges and
//! channels.

use super::{Candidate, Ctx, Tilt, fit_lines, parallel, tilt};
use crate::kind::{Expected, PatternKind};

pub(super) fn find(ctx: &Ctx<'_>, found: &mut Vec<Candidate>) {
    for n in [6, 5] {
        let Some(w) = ctx.last(n) else { continue };
        let Some(f) = fit_lines(ctx, w) else { continue };
        let (Some(first), Some(last)) = (w.first(), w.last()) else {
            continue;
        };
        let (x0, x1) = (first.index as f64, last.index as f64);
        let width0 = f.upper.at(x0) - f.lower.at(x0);
        let width1 = f.upper.at(x1) - f.lower.at(x1);
        let converging = width1 < width0;
        let apex = f.upper.meets(&f.lower).filter(|a| *a > x1);
        let parallel = parallel(&f.upper, &f.lower);
        let tilts = (
            tilt(&f.upper, f.span, ctx.atr),
            tilt(&f.lower, f.span, ctx.atr),
        );
        // Price came into a symmetric triangle from below when its first pivot is a high
        let came = if first.high {
            Expected::Up
        } else {
            Expected::Down
        };
        let (kind, expected) = match tilts {
            (Tilt::Flat, Tilt::Rising) if converging => {
                (PatternKind::AscendingTriangle, Expected::Up)
            }
            (Tilt::Falling, Tilt::Flat) if converging => {
                (PatternKind::DescendingTriangle, Expected::Down)
            }
            (Tilt::Falling, Tilt::Rising) => (PatternKind::SymmetricTriangle, came),
            (Tilt::Rising, Tilt::Falling) => (PatternKind::BroadeningTriangle, Expected::Either),
            (Tilt::Rising, Tilt::Rising) if parallel => {
                (PatternKind::AscendingChannel, Expected::Either)
            }
            (Tilt::Rising, Tilt::Rising) if converging => {
                (PatternKind::RisingWedge, Expected::Down)
            }
            (Tilt::Falling, Tilt::Falling) if parallel => {
                (PatternKind::DescendingChannel, Expected::Either)
            }
            (Tilt::Falling, Tilt::Falling) if converging => {
                (PatternKind::FallingWedge, Expected::Up)
            }
            _ => continue,
        };
        found.push(Candidate {
            kind,
            pivots: w.to_vec(),
            upper: Some(f.upper),
            lower: Some(f.lower),
            invalid_above: None,
            invalid_below: None,
            height: width0.max(width1),
            expected,
            apex: if converging { apex } else { None },
            fit: f.fit,
            extra: n - 5,
        });
        return;
    }
}
