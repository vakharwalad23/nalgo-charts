//! Heikin-Ashi candles and candle patterns.

mod adaptive;
mod classic;
mod pattern;
mod window;

#[cfg(test)]
mod tests;

pub(crate) use adaptive::span;
pub(crate) use pattern::{Options, Pattern, Reversal, reversal};

use super::{Indicator, Input, set};
use crate::catalog::Func;
use crate::ir::Value;

/// Whether `func` is a candle pattern.
pub(crate) const fn is_pattern(func: Func) -> bool {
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
            | Func::DragonflyDoji
            | Func::GravestoneDoji
            | Func::SpinningTop
            | Func::PiercingLine
            | Func::DarkCloudCover
            | Func::TweezerTop
            | Func::TweezerBottom
            | Func::BullishKicker
            | Func::BearishKicker
            | Func::ThreeInsideUp
            | Func::ThreeInsideDown
            | Func::ThreeOutsideUp
            | Func::ThreeOutsideDown
    )
}

/// `ha(series)`: open, high, low, close.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeikinAshi {
    prev: Option<(f64, f64)>,
}

impl Indicator for HeikinAshi {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            (0..4).for_each(|i| set(out, i, None));
            return;
        };
        let close = (bar.open + bar.high + bar.low + bar.close) / 4.0;
        let open = match self.prev {
            Some((o, c)) => (o + c) / 2.0,
            None => (bar.open + bar.close) / 2.0,
        };
        self.prev = Some((open, close));
        set(out, 0, Some(open));
        set(out, 1, Some(bar.high.max(open).max(close)));
        set(out, 2, Some(bar.low.min(open).min(close)));
        set(out, 3, Some(close));
    }
}
