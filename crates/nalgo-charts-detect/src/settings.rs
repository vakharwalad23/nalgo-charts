//! Tolerances and sizes of the detector. They are fixed in code so a chart and the
//! indicators on it find the same patterns.

use serde::{Deserialize, Serialize};

/// Pivot size: how far price must turn, in ATR, to confirm a swing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    /// 1.5 ATR, 3 bars.
    Small,
    /// 3 ATR, 5 bars.
    Medium,
    /// 6 ATR, 10 bars.
    Large,
}

impl Scale {
    /// Every scale.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Snake case name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    /// The scale named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The turn that confirms a pivot, in ATR.
    pub const fn depth(self) -> f64 {
        match self {
            Self::Small => 1.5,
            Self::Medium => 3.0,
            Self::Large => 6.0,
        }
    }

    /// Fewest bars between two pivots.
    pub const fn min_bars(self) -> u64 {
        match self {
            Self::Small => 3,
            Self::Medium => 5,
            Self::Large => 10,
        }
    }
}

/// What counts as a breakout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakoutOn {
    /// A close beyond the level by `BREAKOUT_ATR`.
    #[default]
    Close,
    /// A high or low through the level.
    Touch,
}

/// Choices one detector runs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Options {
    /// Pivot size.
    pub scale: Scale,
    /// What counts as a breakout.
    pub breakout_on: BreakoutOn,
    /// A breakout bar needs `VOLUME_MULTIPLE` times the average volume (ignored without volume).
    pub volume_confirm: bool,
    /// Day (or longer) bars, which space double tops further apart.
    pub daily: bool,
}

impl Options {
    /// Closing breakouts, no volume check, intraday bars.
    pub const fn new(scale: Scale) -> Self {
        Self {
            scale,
            breakout_on: BreakoutOn::Close,
            volume_confirm: false,
            daily: false,
        }
    }

    /// Fewest bars between the tops of a double top.
    pub const fn min_separation(&self) -> u64 {
        if self.daily { 22 } else { 10 }
    }
}

/// Bars of the average true range.
pub const ATR_BARS: usize = 14;
/// Two prices are equal within this percent of their average (Lo, Mamaysky and Wang).
pub const EQUAL_PCT: f64 = 1.5;
/// And within this many ATR.
pub const EQUAL_ATR: f64 = 1.0;
/// Rectangle tops (and bottoms) lie within this percent of their average.
pub const RECTANGLE_PCT: f64 = 0.75;
/// The low between double tops lies at least this many ATR below them.
pub const DOUBLE_DEPTH_ATR: f64 = 2.0;
/// A head stands at least this many ATR beyond its shoulders.
pub const HEAD_ATR: f64 = 1.0;
/// A pivot lies within this many ATR of its line, and no close passes a line by more.
pub const ERROR_ATR: f64 = 0.3;
/// A line is flat when it moves less than this many ATR over the pattern.
pub const FLAT_ATR: f64 = 0.5;
/// Two lines are parallel when their slopes differ by less than this percent.
pub const PARALLEL_PCT: f64 = 20.0;
/// A close beyond the level by this many ATR breaks out.
pub const BREAKOUT_ATR: f64 = 0.1;
/// A close back inside within this many bars fails the breakout.
pub const FAIL_BARS: u64 = 5;
/// Volume a confirmed breakout needs, as a multiple of the average.
pub const VOLUME_MULTIPLE: f64 = 1.5;
/// Bars the volume average covers.
pub const VOLUME_BARS: usize = 20;
/// Longest pattern, in bars.
pub const MAX_BARS: u64 = 250;
/// A pattern still forming after this many bars past its last pivot, or its own length if
/// longer, expires.
pub const MIN_WAIT_BARS: u64 = 10;
/// A triangle or wedge expires this far along the way to its apex.
pub const APEX_SHARE: f64 = 0.9;
/// Flag and pennant poles move at least this many ATR.
pub const POLE_ATR: f64 = 4.0;
/// Within this many bars.
pub const POLE_BARS: u64 = 15;
/// A flag gives back less than this share of its pole.
pub const FLAG_RETRACE: f64 = 0.5;
/// Flag length in bars.
pub const FLAG_BARS: (u64, u64) = (5, 25);
/// Pennant length in bars.
pub const PENNANT_BARS: (u64, u64) = (5, 20);
/// Most live patterns per detector.
pub const MAX_LIVE: usize = 10;
/// Confirmed pivots kept.
pub const PIVOTS_KEPT: usize = 8;
/// Closed bars kept, enough for the longest pattern and the move before it.
pub const BARS_KEPT: usize = 512;
/// Share of a session's possible bars a pattern's window must have; below it the shape is drawn
/// by a few trades, not by a market.
pub const DENSE_SHARE: f64 = 0.8;
/// Bars this far apart belong to different sessions, so nothing is missing between them.
pub const SESSION_BREAK_MS: i64 = 4 * 3_600_000;
/// Bars of history a detector needs to find the largest patterns.
pub const WARMUP_BARS: usize = 500;
