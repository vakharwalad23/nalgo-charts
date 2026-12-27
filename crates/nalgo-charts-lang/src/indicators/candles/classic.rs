//! Candle shapes as fixed ratios of each bar's own range, the original definitions every call
//! without a profile keeps.

use super::window::Window;
use crate::catalog::Func;
use crate::indicators::Bar;

fn body(b: &Bar) -> f64 {
    (b.close - b.open).abs()
}

fn range(b: &Bar) -> f64 {
    b.high - b.low
}

fn rising(b: &Bar) -> bool {
    b.close > b.open
}

fn falling(b: &Bar) -> bool {
    b.close < b.open
}

fn top(b: &Bar) -> f64 {
    b.open.max(b.close)
}

fn bottom(b: &Bar) -> f64 {
    b.open.min(b.close)
}

fn hammer(b: &Bar) -> bool {
    let r = range(b);
    r > 0.0 && bottom(b) >= b.high - r / 3.0 && bottom(b) - b.low >= 2.0 * body(b)
}

fn inverted_hammer(b: &Bar) -> bool {
    let r = range(b);
    r > 0.0 && top(b) <= b.low + r / 3.0 && b.high - top(b) >= 2.0 * body(b)
}

/// A long bar: its body is at least half its range.
fn long(b: &Bar) -> bool {
    range(b) > 0.0 && body(b) >= 0.5 * range(b)
}

/// Whether `func` has a classic definition; the others use the adaptive one in both profiles.
pub(crate) const fn has(func: Func) -> bool {
    matches!(
        func,
        Func::Doji
            | Func::Hammer
            | Func::InvertedHammer
            | Func::ShootingStar
            | Func::HangingMan
            | Func::BullishEngulfing
            | Func::BearishEngulfing
            | Func::BullishHarami
            | Func::BearishHarami
            | Func::InsideBar
            | Func::OutsideBar
            | Func::Marubozu
            | Func::MorningStar
            | Func::EveningStar
            | Func::ThreeWhiteSoldiers
            | Func::ThreeBlackCrows
    )
}

/// Bars the classic test reads.
pub(crate) const fn reads(func: Func) -> usize {
    match func {
        Func::Doji | Func::Hammer | Func::InvertedHammer | Func::Marubozu => 1,
        Func::MorningStar
        | Func::EveningStar
        | Func::ThreeWhiteSoldiers
        | Func::ThreeBlackCrows => 3,
        _ => 2,
    }
}

/// Whether `func` matches on the newest bar; `None` while the window is too short.
pub(crate) fn test(func: Func, window: &Window) -> Option<bool> {
    if window.len() < reads(func) {
        return None;
    }
    let b = window.at(0)?;
    let p = window.at(1);
    let pp = window.at(2);
    let hit = match (func, p, pp) {
        (Func::Doji, ..) => range(b) > 0.0 && body(b) <= 0.1 * range(b),
        (Func::Hammer, ..) => hammer(b),
        (Func::InvertedHammer, ..) => inverted_hammer(b),
        (Func::Marubozu, ..) => range(b) > 0.0 && body(b) >= 0.95 * range(b),
        (Func::ShootingStar, Some(p), _) => inverted_hammer(b) && rising(p),
        (Func::HangingMan, Some(p), _) => hammer(b) && rising(p),
        (Func::BullishEngulfing, Some(p), _) => {
            rising(b) && falling(p) && b.open <= p.close && b.close >= p.open && body(b) > body(p)
        }
        (Func::BearishEngulfing, Some(p), _) => {
            falling(b) && rising(p) && b.open >= p.close && b.close <= p.open && body(b) > body(p)
        }
        (Func::BullishHarami, Some(p), _) => {
            rising(b) && falling(p) && top(b) <= p.open && bottom(b) >= p.close && body(b) < body(p)
        }
        (Func::BearishHarami, Some(p), _) => {
            falling(b) && rising(p) && top(b) <= p.close && bottom(b) >= p.open && body(b) < body(p)
        }
        (Func::InsideBar, Some(p), _) => b.high < p.high && b.low > p.low,
        (Func::OutsideBar, Some(p), _) => b.high > p.high && b.low < p.low,
        (Func::MorningStar, Some(p), Some(first)) => {
            falling(first)
                && long(first)
                && body(p) <= 0.3 * body(first)
                && rising(b)
                && b.close > (first.open + first.close) / 2.0
        }
        (Func::EveningStar, Some(p), Some(first)) => {
            rising(first)
                && long(first)
                && body(p) <= 0.3 * body(first)
                && falling(b)
                && b.close < (first.open + first.close) / 2.0
        }
        (Func::ThreeWhiteSoldiers, Some(p), Some(first)) => {
            rising(first)
                && rising(p)
                && rising(b)
                && p.open >= first.open
                && p.open <= first.close
                && p.close > first.close
                && b.open >= p.open
                && b.open <= p.close
                && b.close > p.close
        }
        (Func::ThreeBlackCrows, Some(p), Some(first)) => {
            falling(first)
                && falling(p)
                && falling(b)
                && p.open <= first.open
                && p.open >= first.close
                && p.close < first.close
                && b.open <= p.open
                && b.open >= p.close
                && b.close < p.close
        }
        _ => false,
    };
    Some(hit)
}
