//! The candle patterns as a list for pickers and alert rules: each pattern's function, the bars
//! it spans, which way it points and what kind of signal it is.

use serde::Serialize;

use super::{Func, spec};
use crate::indicators::candles::{self, Reversal};

/// Which way a candle pattern points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CandleDirection {
    /// Expects a rise.
    Bullish,
    /// Expects a fall.
    Bearish,
    /// Points the way its own candle closed.
    ByColour,
    /// Points nowhere on its own.
    Neutral,
}

/// What kind of signal a candle pattern is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CandleSignal {
    /// Turns the trend before it; checked against that trend when a trend rule is set.
    Reversal,
    /// Carries the move on.
    Continuation,
    /// Shows a balance of buyers and sellers.
    Indecision,
}

/// One candle pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandlePattern {
    /// The function.
    pub func: Func,
    /// Bars it spans, newest included.
    pub bars: u8,
    /// Which way it points.
    pub direction: CandleDirection,
    /// What kind of signal it is.
    pub signal: CandleSignal,
    /// The TA-Lib function whose definition the adaptive profile follows.
    pub ta_lib: Option<&'static str>,
}

impl CandlePattern {
    /// The function name.
    pub fn name(&self) -> &'static str {
        spec(self.func).map_or("", |s| s.name)
    }

    /// The name as people read it, in sentence case: `three_white_soldiers` reads
    /// `Three white soldiers`.
    pub fn label(&self) -> String {
        let mut words = self.name().replace('_', " ");
        if let Some(first) = words.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        words
    }

    /// One line on the shape.
    pub fn doc(&self) -> &'static str {
        spec(self.func).map_or("", |s| s.doc)
    }
}

const fn p(func: Func, signal: CandleSignal, ta_lib: Option<&'static str>) -> CandlePattern {
    let direction = match (candles::reversal(func), func) {
        (Reversal::Up, _) | (_, Func::ThreeWhiteSoldiers) => CandleDirection::Bullish,
        (Reversal::Down, _) | (_, Func::ThreeBlackCrows) => CandleDirection::Bearish,
        (_, Func::Marubozu) => CandleDirection::ByColour,
        _ => CandleDirection::Neutral,
    };
    CandlePattern {
        func,
        bars: candles::span(func) as u8,
        direction,
        signal,
        ta_lib,
    }
}

use CandleSignal::{Continuation, Indecision, Reversal as Rev};

/// Every candle pattern, one-bar patterns first.
pub static CANDLE_PATTERNS: &[CandlePattern] = &[
    p(Func::Doji, Indecision, Some("CDLDOJI")),
    p(Func::DragonflyDoji, Rev, Some("CDLDRAGONFLYDOJI")),
    p(Func::GravestoneDoji, Rev, Some("CDLGRAVESTONEDOJI")),
    p(Func::SpinningTop, Indecision, Some("CDLSPINNINGTOP")),
    p(Func::Hammer, Rev, Some("CDLHAMMER")),
    p(Func::InvertedHammer, Rev, Some("CDLINVERTEDHAMMER")),
    p(Func::Marubozu, Continuation, Some("CDLMARUBOZU")),
    p(Func::ShootingStar, Rev, Some("CDLSHOOTINGSTAR")),
    p(Func::HangingMan, Rev, Some("CDLHANGINGMAN")),
    p(Func::BullishEngulfing, Rev, Some("CDLENGULFING")),
    p(Func::BearishEngulfing, Rev, Some("CDLENGULFING")),
    p(Func::BullishHarami, Rev, Some("CDLHARAMI")),
    p(Func::BearishHarami, Rev, Some("CDLHARAMI")),
    p(Func::PiercingLine, Rev, Some("CDLPIERCING")),
    p(Func::DarkCloudCover, Rev, Some("CDLDARKCLOUDCOVER")),
    p(Func::TweezerTop, Rev, None),
    p(Func::TweezerBottom, Rev, None),
    p(Func::BullishKicker, Rev, Some("CDLKICKING")),
    p(Func::BearishKicker, Rev, Some("CDLKICKING")),
    p(Func::InsideBar, Indecision, None),
    p(Func::OutsideBar, Indecision, None),
    p(Func::MorningStar, Rev, Some("CDLMORNINGSTAR")),
    p(Func::EveningStar, Rev, Some("CDLEVENINGSTAR")),
    p(Func::ThreeInsideUp, Rev, Some("CDL3INSIDE")),
    p(Func::ThreeInsideDown, Rev, Some("CDL3INSIDE")),
    p(Func::ThreeOutsideUp, Rev, Some("CDL3OUTSIDE")),
    p(Func::ThreeOutsideDown, Rev, Some("CDL3OUTSIDE")),
    p(
        Func::ThreeWhiteSoldiers,
        Continuation,
        Some("CDL3WHITESOLDIERS"),
    ),
    p(Func::ThreeBlackCrows, Continuation, Some("CDL3BLACKCROWS")),
];

/// The pattern named `name`.
pub fn candle_pattern(name: &str) -> Option<&'static CandlePattern> {
    CANDLE_PATTERNS.iter().find(|c| c.name() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_candle_function_is_listed_once_with_a_name() {
        let listed: Vec<Func> = CANDLE_PATTERNS.iter().map(|c| c.func).collect();
        let functions: Vec<Func> = crate::catalog::FUNCTIONS
            .iter()
            .map(|f| f.func)
            .filter(|f| candles::is_pattern(*f))
            .collect();
        assert_eq!(listed.len(), functions.len());
        assert!(functions.iter().all(|f| listed.contains(f)));
        assert!(CANDLE_PATTERNS.iter().all(|c| !c.name().is_empty()));
        assert_eq!(
            candle_pattern("hammer").unwrap().direction,
            CandleDirection::Bullish
        );
        assert_eq!(candle_pattern("hammer").unwrap().bars, 1);
        assert_eq!(candle_pattern("three_black_crows").unwrap().bars, 4);
        assert_eq!(
            candle_pattern("marubozu").unwrap().direction,
            CandleDirection::ByColour
        );
        assert!(candle_pattern("nope").is_none());
    }
}
