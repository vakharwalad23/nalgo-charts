//! A found pattern and the stage machine it moves through: forming, then breakout, failed,
//! target, invalidated or expired. Stages only advance, and a pattern freezes at its breakout.

use serde::Serialize;

use crate::bars::{Bar, Recent};
use crate::kind::{Direction, Expected, PatternKind, Stage};
use crate::line::Line;
use crate::pivots::Pivot;
use crate::quality::{Parts, mean_range};
use crate::rules::Candidate;
use crate::settings::{
    APEX_SHARE, BREAKOUT_ATR, BreakoutOn, FAIL_BARS, MAX_BARS, MIN_WAIT_BARS, Options, Scale,
    VOLUME_MULTIPLE,
};

/// A pattern and where it stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pattern {
    /// Stable id: kind, scale and the first pivot's time, 52 bits so a number holds it exactly.
    pub id: u64,
    /// Kind.
    pub kind: PatternKind,
    /// Pivot scale.
    pub scale: Scale,
    /// Stage.
    pub stage: Stage,
    /// The breakout it points to.
    pub expected: Expected,
    /// The way it broke, once it did.
    pub direction: Option<Direction>,
    /// Its pivots, oldest first.
    pub pivots: Vec<Pivot>,
    /// Line a move up breaks.
    pub upper: Option<Line>,
    /// Line a move down breaks.
    pub lower: Option<Line>,
    /// Breakout level: the broken line at the breakout bar, or while forming the expected line
    /// at the newest bar.
    pub breakout: Option<f64>,
    /// Measured target from the breakout level.
    pub target: Option<f64>,
    /// A close beyond it invalidates a forming pattern.
    pub invalidation: Option<f64>,
    /// Quality score, 1 to 10.
    pub quality: u8,
    /// Bar index it was found on.
    pub found_index: u64,
    /// Bar index of the breakout.
    pub breakout_index: Option<u64>,
    /// Bar index of the newest stage.
    pub stage_index: u64,
    /// Bar time of the newest stage, Unix milliseconds.
    pub stage_time: i64,
    #[serde(skip)]
    pub(crate) height: f64,
    #[serde(skip)]
    pub(crate) apex: Option<f64>,
    #[serde(skip)]
    pub(crate) invalid_above: Option<f64>,
    #[serde(skip)]
    pub(crate) invalid_below: Option<f64>,
    #[serde(skip)]
    pub(crate) parts: Parts,
}

/// 64-bit FNV-1a, folded to 52 bits.
pub(crate) fn pattern_id(kind: PatternKind, scale: Scale, first_time: i64) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let bytes = kind
        .name()
        .bytes()
        .chain(*b"/")
        .chain(scale.name().bytes())
        .chain(first_time.to_le_bytes());
    for b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash & ((1 << 52) - 1)
}

impl Pattern {
    pub(crate) fn new(c: Candidate, scale: Scale, index: u64, bar: &Bar, parts: Parts) -> Self {
        let first_time = c.pivots.first().map_or(0, |p| p.time);
        let mut p = Self {
            id: pattern_id(c.kind, scale, first_time),
            kind: c.kind,
            scale,
            stage: Stage::Forming,
            expected: c.expected,
            direction: None,
            pivots: Vec::new(),
            upper: None,
            lower: None,
            breakout: None,
            target: None,
            invalidation: None,
            quality: parts.score(),
            found_index: index,
            breakout_index: None,
            stage_index: index,
            stage_time: bar.time,
            height: 0.0,
            apex: None,
            invalid_above: None,
            invalid_below: None,
            parts,
        };
        p.refit(c, parts, index);
        p
    }

    /// Takes the newer fit of the same pattern while it forms.
    pub(crate) fn refit(&mut self, c: Candidate, parts: Parts, index: u64) {
        self.pivots = c.pivots;
        self.upper = c.upper;
        self.lower = c.lower;
        self.height = c.height;
        self.apex = c.apex;
        self.invalid_above = c.invalid_above;
        self.invalid_below = c.invalid_below;
        self.invalidation = c.invalid_above.or(c.invalid_below);
        self.parts = parts;
        self.quality = parts.score();
        self.levels(index);
    }

    /// Index of the first pivot.
    pub fn first_index(&self) -> u64 {
        self.pivots.first().map_or(0, |p| p.index)
    }

    /// Index of the last pivot.
    pub fn last_index(&self) -> u64 {
        self.pivots.last().map_or(0, |p| p.index)
    }

    // While forming, the level and target follow the expected line to the newest bar
    fn levels(&mut self, index: u64) {
        let x = index as f64;
        let (line, sign) = match self.expected {
            Expected::Down => (self.lower, -1.0),
            Expected::Up | Expected::Either => match self.upper {
                Some(u) => (Some(u), 1.0),
                None => (self.lower, -1.0),
            },
        };
        self.breakout = line.map(|l| l.at(x));
        self.target = self.breakout.map(|b| b + sign * self.height);
    }

    fn enter(&mut self, stage: Stage, index: u64, bar: &Bar) {
        self.stage = stage;
        self.stage_index = index;
        self.stage_time = bar.time;
    }

    /// Moves the pattern on by a closed bar; returns true when its stage changed. A pattern that
    /// broke out and has waited long enough without failing or reaching its target ends without
    /// a stage of its own (`dropped`).
    pub(crate) fn step(
        &mut self,
        index: u64,
        bar: &Bar,
        atr: f64,
        options: &Options,
        bars: &Recent,
        dropped: &mut bool,
    ) -> bool {
        match self.stage {
            Stage::Forming => self.forming(index, bar, atr, options, bars),
            Stage::Breakout => self.broken(index, bar, dropped),
            Stage::Failed | Stage::Target | Stage::Invalidated | Stage::Expired => false,
        }
    }

    fn forming(
        &mut self,
        index: u64,
        bar: &Bar,
        atr: f64,
        options: &Options,
        bars: &Recent,
    ) -> bool {
        let x = index as f64;
        let above = self.invalid_above.is_some_and(|v| bar.close > v);
        let below = self.invalid_below.is_some_and(|v| bar.close < v);
        if above || below {
            self.enter(Stage::Invalidated, index, bar);
            return true;
        }
        let up_level = self.upper.map(|l| l.at(x));
        let down_level = self.lower.map(|l| l.at(x));
        let margin = BREAKOUT_ATR * atr;
        let (up, down) = match options.breakout_on {
            BreakoutOn::Close => (
                up_level.is_some_and(|u| bar.close > u + margin),
                down_level.is_some_and(|d| bar.close < d - margin),
            ),
            BreakoutOn::Touch => (
                up_level.is_some_and(|u| bar.high > u),
                down_level.is_some_and(|d| bar.low < d),
            ),
        };
        let way = match (up, down, up_level, down_level) {
            (true, true, Some(u), Some(d)) => Some(if bar.close >= (u + d) / 2.0 {
                Direction::Up
            } else {
                Direction::Down
            }),
            (true, _, _, _) => Some(Direction::Up),
            (_, true, _, _) => Some(Direction::Down),
            _ => None,
        };
        let volume = bars.volume_average();
        let confirmed =
            !options.volume_confirm || volume.is_none_or(|avg| bar.volume >= VOLUME_MULTIPLE * avg);
        if let Some(way) = way
            && confirmed
        {
            let level = match way {
                Direction::Up => up_level,
                Direction::Down => down_level,
            };
            self.direction = Some(way);
            self.breakout = level;
            self.target = level.map(|l| l + way.sign() * self.height);
            self.breakout_index = Some(index);
            let range = mean_range(bars, self.first_index(), index.saturating_sub(1));
            self.quality = self.parts.at_breakout(bar, range, volume);
            self.enter(Stage::Breakout, index, bar);
            return true;
        }
        let first = self.first_index();
        let last = self.last_index();
        let wait = (last - first).max(MIN_WAIT_BARS);
        let apex = self
            .apex
            .is_some_and(|a| x >= first as f64 + APEX_SHARE * (a - first as f64));
        if index - last > wait || index - first > MAX_BARS || apex {
            self.enter(Stage::Expired, index, bar);
            return true;
        }
        self.levels(index);
        false
    }

    fn broken(&mut self, index: u64, bar: &Bar, dropped: &mut bool) -> bool {
        let (Some(way), Some(level), Some(target), Some(at)) = (
            self.direction,
            self.breakout,
            self.target,
            self.breakout_index,
        ) else {
            *dropped = true;
            return false;
        };
        if index <= at {
            return false;
        }
        let reached = match way {
            Direction::Up => bar.high >= target,
            Direction::Down => bar.low <= target,
        };
        if reached {
            self.enter(Stage::Target, index, bar);
            return true;
        }
        let back = match way {
            Direction::Up => bar.close < level,
            Direction::Down => bar.close > level,
        };
        if back && index - at <= FAIL_BARS {
            self.enter(Stage::Failed, index, bar);
            return true;
        }
        let length = (self.last_index() - self.first_index()).max(MIN_WAIT_BARS);
        if index - at > (3 * length).min(MAX_BARS) {
            *dropped = true;
        }
        false
    }
}
