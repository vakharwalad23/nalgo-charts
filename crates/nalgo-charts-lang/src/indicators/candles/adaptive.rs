//! Candle shapes measured against recent bars, as TA-Lib 0.6 defines them: every "long",
//! "short", "near" and "equal" compares with an average of the bars before the candle tested.

use super::window::Window;
use crate::catalog::Func;

/// What a setting averages.
#[derive(Clone, Copy, Debug)]
enum Measure {
    Body,
    HighLow,
}

/// A TA-Lib candle setting: what is averaged, over how many earlier bars, times a factor.
#[derive(Clone, Copy, Debug)]
struct Setting {
    measure: Measure,
    // 0 measures the candle itself instead of an average of earlier bars
    period: usize,
    factor: f64,
}

const BODY_LONG: Setting = Setting {
    measure: Measure::Body,
    period: 10,
    factor: 1.0,
};
const BODY_SHORT: Setting = Setting {
    measure: Measure::Body,
    period: 10,
    factor: 1.0,
};
const BODY_DOJI: Setting = Setting {
    measure: Measure::HighLow,
    period: 10,
    factor: 0.1,
};
const SHADOW_LONG: Setting = Setting {
    measure: Measure::Body,
    period: 0,
    factor: 1.0,
};
const SHADOW_VERY_SHORT: Setting = Setting {
    measure: Measure::HighLow,
    period: 10,
    factor: 0.1,
};
const NEAR: Setting = Setting {
    measure: Measure::HighLow,
    period: 5,
    factor: 0.2,
};
const FAR: Setting = Setting {
    measure: Measure::HighLow,
    period: 5,
    factor: 0.6,
};
const EQUAL: Setting = Setting {
    measure: Measure::HighLow,
    period: 5,
    factor: 0.05,
};

/// How far a star's third candle must close into the first candle's body (TA-Lib default).
const STAR_PENETRATION: f64 = 0.3;
/// How far a dark cloud cover or piercing line closes into the first body.
const CLOUD_PENETRATION: f64 = 0.5;

/// Bars before the oldest candle a pattern tests that the longest setting reads.
pub(crate) const LOOKBACK: usize = 10;

/// Candles of one pattern test, newest at 0.
struct Candles<'a> {
    window: &'a Window,
}

impl Candles<'_> {
    fn o(&self, back: usize) -> f64 {
        self.window.at(back).map_or(f64::NAN, |b| b.open)
    }

    fn h(&self, back: usize) -> f64 {
        self.window.at(back).map_or(f64::NAN, |b| b.high)
    }

    fn l(&self, back: usize) -> f64 {
        self.window.at(back).map_or(f64::NAN, |b| b.low)
    }

    fn c(&self, back: usize) -> f64 {
        self.window.at(back).map_or(f64::NAN, |b| b.close)
    }

    fn body(&self, back: usize) -> f64 {
        (self.c(back) - self.o(back)).abs()
    }

    fn top(&self, back: usize) -> f64 {
        self.c(back).max(self.o(back))
    }

    fn bottom(&self, back: usize) -> f64 {
        self.c(back).min(self.o(back))
    }

    fn upper(&self, back: usize) -> f64 {
        self.h(back) - self.top(back)
    }

    fn lower(&self, back: usize) -> f64 {
        self.bottom(back) - self.l(back)
    }

    // TA-Lib's colour: a candle with close equal to open counts as white
    fn white(&self, back: usize) -> bool {
        self.c(back) >= self.o(back)
    }

    fn black(&self, back: usize) -> bool {
        !self.white(back)
    }

    fn measure(&self, measure: Measure, back: usize) -> f64 {
        match measure {
            Measure::Body => self.body(back),
            Measure::HighLow => self.h(back) - self.l(back),
        }
    }

    // The setting's reference for the candle `back` bars ago; NaN while too few bars came
    // before it, so every comparison with it is false
    fn avg(&self, setting: Setting, back: usize) -> f64 {
        if setting.period == 0 {
            return setting.factor * self.measure(setting.measure, back);
        }
        if self.window.len() < back + 1 + setting.period {
            return f64::NAN;
        }
        let sum: f64 = (back + 1..=back + setting.period)
            .map(|k| self.measure(setting.measure, k))
            .sum();
        setting.factor * sum / setting.period as f64
    }
}

/// Bars the pattern spans, newest included.
pub(crate) const fn span(func: Func) -> usize {
    match func {
        Func::Doji
        | Func::DragonflyDoji
        | Func::GravestoneDoji
        | Func::SpinningTop
        | Func::Hammer
        | Func::InvertedHammer
        | Func::Marubozu => 1,
        Func::MorningStar
        | Func::EveningStar
        | Func::ThreeInsideUp
        | Func::ThreeInsideDown
        | Func::ThreeOutsideUp
        | Func::ThreeOutsideDown
        | Func::ThreeWhiteSoldiers => 3,
        // The crows also read the white candle before the first crow
        Func::ThreeBlackCrows => 4,
        _ => 2,
    }
}

/// Bars the test reads: the span and the averages behind its oldest candle.
pub(crate) const fn reads(func: Func) -> usize {
    span(func) + LOOKBACK
}

/// Whether `func` matches on the newest bar of `window`; `None` while the window is too short.
pub(crate) fn test(func: Func, window: &Window) -> Option<bool> {
    if window.len() < reads(func) {
        return None;
    }
    let k = Candles { window };
    let hit = match func {
        Func::Doji => k.body(0) <= k.avg(BODY_DOJI, 0),
        Func::DragonflyDoji => {
            k.body(0) <= k.avg(BODY_DOJI, 0)
                && k.upper(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.lower(0) > k.avg(SHADOW_VERY_SHORT, 0)
        }
        Func::GravestoneDoji => {
            k.body(0) <= k.avg(BODY_DOJI, 0)
                && k.lower(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.upper(0) > k.avg(SHADOW_VERY_SHORT, 0)
        }
        Func::SpinningTop => {
            k.body(0) < k.avg(BODY_SHORT, 0) && k.upper(0) > k.body(0) && k.lower(0) > k.body(0)
        }
        Func::Hammer => {
            k.body(0) < k.avg(BODY_SHORT, 0)
                && k.lower(0) > k.avg(SHADOW_LONG, 0)
                && k.upper(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.bottom(0) <= k.l(1) + k.avg(NEAR, 1)
        }
        Func::HangingMan => {
            k.body(0) < k.avg(BODY_SHORT, 0)
                && k.lower(0) > k.avg(SHADOW_LONG, 0)
                && k.upper(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.bottom(0) >= k.h(1) - k.avg(NEAR, 1)
        }
        Func::InvertedHammer => {
            k.body(0) < k.avg(BODY_SHORT, 0)
                && k.upper(0) > k.avg(SHADOW_LONG, 0)
                && k.lower(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.top(0) < k.bottom(1)
        }
        Func::ShootingStar => {
            k.body(0) < k.avg(BODY_SHORT, 0)
                && k.upper(0) > k.avg(SHADOW_LONG, 0)
                && k.lower(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.bottom(0) > k.top(1)
        }
        Func::Marubozu => {
            k.body(0) > k.avg(BODY_LONG, 0)
                && k.upper(0) < k.avg(SHADOW_VERY_SHORT, 0)
                && k.lower(0) < k.avg(SHADOW_VERY_SHORT, 0)
        }
        Func::BullishEngulfing => {
            k.white(0)
                && k.black(1)
                && ((k.c(0) >= k.o(1) && k.o(0) < k.c(1)) || (k.c(0) > k.o(1) && k.o(0) <= k.c(1)))
        }
        Func::BearishEngulfing => {
            k.black(0)
                && k.white(1)
                && ((k.o(0) >= k.c(1) && k.c(0) < k.o(1)) || (k.o(0) > k.c(1) && k.c(0) <= k.o(1)))
        }
        Func::BullishHarami | Func::BearishHarami => {
            let first_black = matches!(func, Func::BullishHarami);
            k.black(1) == first_black
                && k.body(1) > k.avg(BODY_LONG, 1)
                && k.body(0) <= k.avg(BODY_SHORT, 0)
                && k.top(0) <= k.top(1)
                && k.bottom(0) >= k.bottom(1)
        }
        Func::PiercingLine => {
            k.black(1)
                && k.body(1) > k.avg(BODY_LONG, 1)
                && k.white(0)
                && k.body(0) > k.avg(BODY_LONG, 0)
                && k.o(0) < k.l(1)
                && k.c(0) < k.o(1)
                && k.c(0) > k.c(1) + k.body(1) * CLOUD_PENETRATION
        }
        Func::DarkCloudCover => {
            k.white(1)
                && k.body(1) > k.avg(BODY_LONG, 1)
                && k.black(0)
                && k.o(0) > k.h(1)
                && k.c(0) > k.o(1)
                && k.c(0) < k.c(1) - k.body(1) * CLOUD_PENETRATION
        }
        Func::TweezerTop => k.white(1) && k.black(0) && (k.h(0) - k.h(1)).abs() <= k.avg(EQUAL, 1),
        Func::TweezerBottom => {
            k.black(1) && k.white(0) && (k.l(0) - k.l(1)).abs() <= k.avg(EQUAL, 1)
        }
        Func::BullishKicker | Func::BearishKicker => {
            let bull = matches!(func, Func::BullishKicker);
            let marubozu = |back: usize| {
                k.body(back) > k.avg(BODY_LONG, back)
                    && k.upper(back) < k.avg(SHADOW_VERY_SHORT, back)
                    && k.lower(back) < k.avg(SHADOW_VERY_SHORT, back)
            };
            let gap = if bull {
                k.l(0) > k.h(1)
            } else {
                k.h(0) < k.l(1)
            };
            k.white(0) == bull && k.black(1) == bull && marubozu(1) && marubozu(0) && gap
        }
        Func::InsideBar => k.h(0) < k.h(1) && k.l(0) > k.l(1),
        Func::OutsideBar => k.h(0) > k.h(1) && k.l(0) < k.l(1),
        Func::MorningStar => {
            k.body(2) > k.avg(BODY_LONG, 2)
                && k.black(2)
                && k.body(1) <= k.avg(BODY_SHORT, 1)
                && k.top(1) < k.bottom(2)
                && k.body(0) > k.avg(BODY_SHORT, 0)
                && k.white(0)
                && k.c(0) > k.c(2) + k.body(2) * STAR_PENETRATION
        }
        Func::EveningStar => {
            k.body(2) > k.avg(BODY_LONG, 2)
                && k.white(2)
                && k.body(1) <= k.avg(BODY_SHORT, 1)
                && k.bottom(1) > k.top(2)
                && k.body(0) > k.avg(BODY_SHORT, 0)
                && k.black(0)
                && k.c(0) < k.c(2) - k.body(2) * STAR_PENETRATION
        }
        Func::ThreeInsideUp | Func::ThreeInsideDown => {
            let up = matches!(func, Func::ThreeInsideUp);
            let inside = k.body(2) > k.avg(BODY_LONG, 2)
                && k.body(1) <= k.avg(BODY_SHORT, 1)
                && k.top(1) < k.top(2)
                && k.bottom(1) > k.bottom(2);
            let out = if up {
                k.black(2) && k.white(0) && k.c(0) > k.o(2)
            } else {
                k.white(2) && k.black(0) && k.c(0) < k.o(2)
            };
            inside && out
        }
        Func::ThreeOutsideUp => {
            k.white(1) && k.black(2) && k.c(1) > k.o(2) && k.o(1) < k.c(2) && k.c(0) > k.c(1)
        }
        Func::ThreeOutsideDown => {
            k.black(1) && k.white(2) && k.o(1) > k.c(2) && k.c(1) < k.o(2) && k.c(0) < k.c(1)
        }
        Func::ThreeWhiteSoldiers => {
            (0..3).all(|b| k.white(b) && k.upper(b) < k.avg(SHADOW_VERY_SHORT, b))
                && k.c(0) > k.c(1)
                && k.c(1) > k.c(2)
                && k.o(1) > k.o(2)
                && k.o(1) <= k.c(2) + k.avg(NEAR, 2)
                && k.o(0) > k.o(1)
                && k.o(0) <= k.c(1) + k.avg(NEAR, 1)
                && k.body(1) > k.body(2) - k.avg(FAR, 2)
                && k.body(0) > k.body(1) - k.avg(FAR, 1)
                && k.body(0) > k.avg(BODY_SHORT, 0)
        }
        Func::ThreeBlackCrows => {
            k.white(3)
                && (0..3).all(|b| k.black(b) && k.lower(b) < k.avg(SHADOW_VERY_SHORT, b))
                && k.o(1) < k.o(2)
                && k.o(1) > k.c(2)
                && k.o(0) < k.o(1)
                && k.o(0) > k.c(1)
                && k.h(3) > k.c(2)
                && k.c(2) > k.c(1)
                && k.c(1) > k.c(0)
        }
        _ => false,
    };
    Some(hit)
}
