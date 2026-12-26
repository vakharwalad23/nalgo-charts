//! Pattern definitions, tested on the newest confirmed pivots each time one confirms.

mod flags;
mod lines;
mod sequence;

#[cfg(test)]
mod tests;

use crate::bars::Recent;
use crate::kind::{Expected, KindSet, PatternKind};
use crate::line::Line;
use crate::pivots::Pivot;
use crate::settings::{ERROR_ATR, FLAT_ATR, MAX_BARS, Options, PARALLEL_PCT};

/// A pattern the rules found on the newest pivots.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub kind: PatternKind,
    pub pivots: Vec<Pivot>,
    /// Broken by a move up through it.
    pub upper: Option<Line>,
    /// Broken by a move down through it.
    pub lower: Option<Line>,
    pub invalid_above: Option<f64>,
    pub invalid_below: Option<f64>,
    /// What the measured target adds to the breakout level.
    pub height: f64,
    pub expected: Expected,
    /// Where converging lines meet.
    pub apex: Option<f64>,
    /// Share of the tolerance the fit used, 0 perfect to 1 at the limit.
    pub fit: f64,
    /// Touches beyond the fewest the pattern needs.
    pub extra: usize,
}

/// What the rules read.
pub(crate) struct Ctx<'a> {
    /// Confirmed pivots, oldest first; the newest just confirmed.
    pub pivots: &'a [Pivot],
    pub bars: &'a Recent,
    pub atr: f64,
    pub options: &'a Options,
    pub kinds: KindSet,
}

impl Ctx<'_> {
    /// The newest `n` pivots, when there are that many.
    fn last(&self, n: usize) -> Option<&[Pivot]> {
        self.pivots.get(self.pivots.len().checked_sub(n)?..)
    }
}

/// Every pattern the newest pivots complete.
pub(crate) fn find(ctx: &Ctx<'_>) -> Vec<Candidate> {
    let mut found = Vec::new();
    sequence::find(ctx, &mut found);
    lines::find(ctx, &mut found);
    flags::find(ctx, &mut found);
    found.retain(|c| ctx.kinds.has(c.kind));
    found
}

/// How a line moves over a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tilt {
    Rising,
    Flat,
    Falling,
}

fn tilt(line: &Line, span: f64, atr: f64) -> Tilt {
    let change = line.slope * span;
    if change.abs() < FLAT_ATR * atr {
        Tilt::Flat
    } else if change > 0.0 {
        Tilt::Rising
    } else {
        Tilt::Falling
    }
}

fn parallel(a: &Line, b: &Line) -> bool {
    (a.slope - b.slope).abs() <= PARALLEL_PCT / 100.0 * a.slope.abs().max(b.slope.abs())
}

fn points(pivots: &[Pivot], high: bool) -> Vec<(f64, f64)> {
    pivots
        .iter()
        .filter(|p| p.high == high)
        .map(|p| (p.index as f64, p.price))
        .collect()
}

/// Two fitted lines through a window's highs and lows, checked against the error tolerance.
struct Fitted {
    upper: Line,
    lower: Line,
    fit: f64,
    span: f64,
}

fn fit_lines(ctx: &Ctx<'_>, window: &[Pivot]) -> Option<Fitted> {
    let first = window.first()?;
    let last = window.last()?;
    let span = last.index.checked_sub(first.index)?;
    if span == 0 || span > MAX_BARS || !ctx.bars.holds(first.index) {
        return None;
    }
    let (highs, lows) = (points(window, true), points(window, false));
    if highs.len() < 2 || lows.len() < 2 {
        return None;
    }
    let upper = Line::fit(&highs)?;
    let lower = Line::fit(&lows)?;
    let tol = ERROR_ATR * ctx.atr;
    let (umax, umean) = upper.residuals(&highs);
    let (lmax, lmean) = lower.residuals(&lows);
    if umax > tol || lmax > tol {
        return None;
    }
    let crossed = |line: &Line, pts: &[(f64, f64)], above: bool| {
        let from = pts.first().map_or(0, |p| p.0 as u64);
        let to = pts.last().map_or(0, |p| p.0 as u64);
        ctx.bars.span(from, to).any(|k| {
            let at = line.at(k.index as f64);
            if above {
                k.bar.close > at + tol
            } else {
                k.bar.close < at - tol
            }
        })
    };
    if crossed(&upper, &highs, true) || crossed(&lower, &lows, false) {
        return None;
    }
    let (x0, x1) = (first.index as f64, last.index as f64);
    if upper.at(x0) <= lower.at(x0) || upper.at(x1) <= lower.at(x1) {
        return None;
    }
    Some(Fitted {
        upper,
        lower,
        fit: umean.max(lmean) / tol,
        span: span as f64,
    })
}
