//! The chart patterns the detector knows, their families and the way each is expected to break.

use serde::{Deserialize, Serialize};

/// A chart pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternKind {
    /// Two equal highs with a low between; breaks down through the low.
    DoubleTop,
    /// Two equal lows with a high between; breaks up through the high.
    DoubleBottom,
    /// Three equal highs with two equal lows between.
    TripleTop,
    /// Three equal lows with two equal highs between.
    TripleBottom,
    /// A head above two equal shoulders, neckline through the lows between.
    HeadAndShoulders,
    /// A head below two equal shoulders, neckline through the highs between.
    InverseHeadAndShoulders,
    /// Equal tops and equal bottoms.
    Rectangle,
    /// Flat upper line, rising lower line.
    AscendingTriangle,
    /// Falling upper line, flat lower line.
    DescendingTriangle,
    /// Falling upper line, rising lower line.
    SymmetricTriangle,
    /// Rising upper line, falling lower line.
    BroadeningTriangle,
    /// Both lines rising, the lower faster.
    RisingWedge,
    /// Both lines falling, the upper faster.
    FallingWedge,
    /// Parallel rising lines.
    AscendingChannel,
    /// Parallel falling lines.
    DescendingChannel,
    /// A rising pole, then a small channel sloping down.
    BullFlag,
    /// A falling pole, then a small channel sloping up.
    BearFlag,
    /// A rising pole, then a small symmetric triangle.
    BullPennant,
    /// A falling pole, then a small symmetric triangle.
    BearPennant,
}

/// Patterns that compete for the same bars: of two overlapping ones of a family and scale, the
/// better one stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Double tops and bottoms.
    Double,
    /// Triple tops and bottoms.
    Triple,
    /// Head and shoulders, both ways.
    HeadAndShoulders,
    /// Rectangles.
    Rectangle,
    /// Triangles.
    Triangle,
    /// Wedges.
    Wedge,
    /// Channels.
    Channel,
    /// Flags.
    Flag,
    /// Pennants.
    Pennant,
}

/// Which way a pattern breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Up.
    Up,
    /// Down.
    Down,
}

impl Direction {
    /// 1 up, -1 down.
    pub const fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }
}

/// The breakout a pattern points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expected {
    /// Up.
    Up,
    /// Down.
    Down,
    /// Either way.
    Either,
}

impl Expected {
    /// 1 up, -1 down, 0 either.
    pub const fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
            Self::Either => 0.0,
        }
    }
}

impl From<Direction> for Expected {
    fn from(way: Direction) -> Self {
        match way {
            Direction::Up => Self::Up,
            Direction::Down => Self::Down,
        }
    }
}

impl PatternKind {
    /// Every pattern, in catalog order.
    pub const ALL: [Self; 19] = [
        Self::DoubleTop,
        Self::DoubleBottom,
        Self::TripleTop,
        Self::TripleBottom,
        Self::HeadAndShoulders,
        Self::InverseHeadAndShoulders,
        Self::Rectangle,
        Self::AscendingTriangle,
        Self::DescendingTriangle,
        Self::SymmetricTriangle,
        Self::BroadeningTriangle,
        Self::RisingWedge,
        Self::FallingWedge,
        Self::AscendingChannel,
        Self::DescendingChannel,
        Self::BullFlag,
        Self::BearFlag,
        Self::BullPennant,
        Self::BearPennant,
    ];

    /// Snake case name, as the API and the language spell it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::DoubleTop => "double_top",
            Self::DoubleBottom => "double_bottom",
            Self::TripleTop => "triple_top",
            Self::TripleBottom => "triple_bottom",
            Self::HeadAndShoulders => "head_and_shoulders",
            Self::InverseHeadAndShoulders => "inverse_head_and_shoulders",
            Self::Rectangle => "rectangle",
            Self::AscendingTriangle => "ascending_triangle",
            Self::DescendingTriangle => "descending_triangle",
            Self::SymmetricTriangle => "symmetric_triangle",
            Self::BroadeningTriangle => "broadening_triangle",
            Self::RisingWedge => "rising_wedge",
            Self::FallingWedge => "falling_wedge",
            Self::AscendingChannel => "ascending_channel",
            Self::DescendingChannel => "descending_channel",
            Self::BullFlag => "bull_flag",
            Self::BearFlag => "bear_flag",
            Self::BullPennant => "bull_pennant",
            Self::BearPennant => "bear_pennant",
        }
    }

    /// The pattern named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Position in [`Self::ALL`], for kind sets.
    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    /// The number the language reads: 1 for the first of [`Self::ALL`] on.
    pub const fn code(self) -> u8 {
        self as u8 + 1
    }

    /// The pattern of a code.
    pub fn of_code(code: f64) -> Option<Self> {
        Self::ALL.into_iter().find(|k| f64::from(k.code()) == code)
    }

    /// Sentence case label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DoubleTop => "Double top",
            Self::DoubleBottom => "Double bottom",
            Self::TripleTop => "Triple top",
            Self::TripleBottom => "Triple bottom",
            Self::HeadAndShoulders => "Head and shoulders",
            Self::InverseHeadAndShoulders => "Inverse head and shoulders",
            Self::Rectangle => "Rectangle",
            Self::AscendingTriangle => "Ascending triangle",
            Self::DescendingTriangle => "Descending triangle",
            Self::SymmetricTriangle => "Symmetric triangle",
            Self::BroadeningTriangle => "Broadening triangle",
            Self::RisingWedge => "Rising wedge",
            Self::FallingWedge => "Falling wedge",
            Self::AscendingChannel => "Ascending channel",
            Self::DescendingChannel => "Descending channel",
            Self::BullFlag => "Bull flag",
            Self::BearFlag => "Bear flag",
            Self::BullPennant => "Bull pennant",
            Self::BearPennant => "Bear pennant",
        }
    }

    /// The breakout it points to, as the catalog lists it (a symmetric triangle follows the
    /// move into it, so either way here).
    pub const fn expected(self) -> Expected {
        match self {
            Self::DoubleTop
            | Self::TripleTop
            | Self::HeadAndShoulders
            | Self::DescendingTriangle
            | Self::RisingWedge
            | Self::BearFlag
            | Self::BearPennant => Expected::Down,
            Self::DoubleBottom
            | Self::TripleBottom
            | Self::InverseHeadAndShoulders
            | Self::AscendingTriangle
            | Self::FallingWedge
            | Self::BullFlag
            | Self::BullPennant => Expected::Up,
            Self::Rectangle
            | Self::SymmetricTriangle
            | Self::BroadeningTriangle
            | Self::AscendingChannel
            | Self::DescendingChannel => Expected::Either,
        }
    }

    /// The family it competes in.
    pub const fn family(self) -> Family {
        match self {
            Self::DoubleTop | Self::DoubleBottom => Family::Double,
            Self::TripleTop | Self::TripleBottom => Family::Triple,
            Self::HeadAndShoulders | Self::InverseHeadAndShoulders => Family::HeadAndShoulders,
            Self::Rectangle => Family::Rectangle,
            Self::AscendingTriangle
            | Self::DescendingTriangle
            | Self::SymmetricTriangle
            | Self::BroadeningTriangle => Family::Triangle,
            Self::RisingWedge | Self::FallingWedge => Family::Wedge,
            Self::AscendingChannel | Self::DescendingChannel => Family::Channel,
            Self::BullFlag | Self::BearFlag => Family::Flag,
            Self::BullPennant | Self::BearPennant => Family::Pennant,
        }
    }

    /// The published definition the detector follows, for the catalog.
    pub const fn definition(self) -> &'static str {
        match self {
            Self::DoubleTop => {
                "Two highs within 1.5 percent and 1 ATR of each other, at least 10 bars apart (22 on day bars), with a low at least 2 ATR below them between; breaks down on a close below that low."
            }
            Self::DoubleBottom => {
                "Two lows within 1.5 percent and 1 ATR of each other, at least 10 bars apart (22 on day bars), with a high at least 2 ATR above them between; breaks up on a close above that high."
            }
            Self::TripleTop => {
                "Three equal highs with two equal lows between; breaks down on a close below the lower of the lows."
            }
            Self::TripleBottom => {
                "Three equal lows with two equal highs between; breaks up on a close above the higher of the highs."
            }
            Self::HeadAndShoulders => {
                "Five pivots: a head at least 1 ATR above two equal shoulders, with equal lows between; breaks down through the neckline joining the lows."
            }
            Self::InverseHeadAndShoulders => {
                "Five pivots: a head at least 1 ATR below two equal shoulders, with equal highs between; breaks up through the neckline joining the highs."
            }
            Self::Rectangle => {
                "At least two tops within 0.75 percent of their average and two bottoms the same, every top above every bottom; breaks either way."
            }
            Self::AscendingTriangle => {
                "A flat upper line and a rising lower line through 5 or 6 pivots; expected to break up."
            }
            Self::DescendingTriangle => {
                "A falling upper line and a flat lower line through 5 or 6 pivots; expected to break down."
            }
            Self::SymmetricTriangle => {
                "A falling upper line and a rising lower line through 5 or 6 pivots; expected to break the way price came in."
            }
            Self::BroadeningTriangle => {
                "A rising upper line and a falling lower line through 5 or 6 pivots; breaks either way."
            }
            Self::RisingWedge => {
                "Two rising lines closing in, the lower rising faster; expected to break down."
            }
            Self::FallingWedge => {
                "Two falling lines closing in, the upper falling faster; expected to break up."
            }
            Self::AscendingChannel => "Two parallel rising lines; breaks either way.",
            Self::DescendingChannel => "Two parallel falling lines; breaks either way.",
            Self::BullFlag => {
                "A rise of at least 4 ATR within 15 bars, then a parallel channel of 5 to 25 bars that does not rise and gives back under half of it; expected to break up."
            }
            Self::BearFlag => {
                "A fall of at least 4 ATR within 15 bars, then a parallel channel of 5 to 25 bars that does not fall and gives back under half of it; expected to break down."
            }
            Self::BullPennant => {
                "A rise of at least 4 ATR within 15 bars, then a small symmetric triangle of 5 to 20 bars; expected to break up."
            }
            Self::BearPennant => {
                "A fall of at least 4 ATR within 15 bars, then a small symmetric triangle of 5 to 20 bars; expected to break down."
            }
        }
    }
}

/// A set of patterns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KindSet(u32);

impl KindSet {
    /// Every pattern.
    pub const ALL: Self = Self((1 << PatternKind::ALL.len()) - 1);

    /// One pattern.
    pub const fn one(kind: PatternKind) -> Self {
        Self(kind.bit())
    }

    /// These patterns.
    pub fn of(kinds: impl IntoIterator<Item = PatternKind>) -> Self {
        Self(kinds.into_iter().fold(0, |set, k| set | k.bit()))
    }

    /// The set of a bit mask (bit i for the i-th of [`PatternKind::ALL`]), unknown bits dropped.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// The bit mask of the set.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether `kind` is in the set.
    pub const fn has(self, kind: PatternKind) -> bool {
        self.0 & kind.bit() != 0
    }
}

/// A stage of a pattern's life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Found on confirmed pivots, not broken yet.
    Forming,
    /// Closed (or traded) beyond its breakout level.
    Breakout,
    /// Closed back inside soon after a breakout.
    Failed,
    /// Reached its measured target after a breakout.
    Target,
    /// Closed beyond its invalidation level before a breakout.
    Invalidated,
    /// Ran out of time (or reached its apex) without a breakout.
    Expired,
}

impl Stage {
    /// Every stage, in the order of their codes.
    pub const ALL: [Self; 6] = [
        Self::Forming,
        Self::Breakout,
        Self::Failed,
        Self::Target,
        Self::Invalidated,
        Self::Expired,
    ];

    /// The number the language reads: 1 forming to 6 expired.
    pub const fn code(self) -> u8 {
        match self {
            Self::Forming => 1,
            Self::Breakout => 2,
            Self::Failed => 3,
            Self::Target => 4,
            Self::Invalidated => 5,
            Self::Expired => 6,
        }
    }

    /// The stage of a code.
    pub fn of_code(code: f64) -> Option<Self> {
        Self::ALL.into_iter().find(|s| f64::from(s.code()) == code)
    }

    /// Snake case name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Forming => "forming",
            Self::Breakout => "breakout",
            Self::Failed => "failed",
            Self::Target => "target",
            Self::Invalidated => "invalidated",
            Self::Expired => "expired",
        }
    }

    /// The stage named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Whether nothing follows it.
    pub const fn is_final(self) -> bool {
        matches!(
            self,
            Self::Failed | Self::Target | Self::Invalidated | Self::Expired
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_bits_and_names_follow_the_list_order() {
        for (i, kind) in PatternKind::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(kind.code()), i + 1);
            assert_eq!(kind.bit(), 1 << i);
            assert_eq!(PatternKind::of_code(f64::from(kind.code())), Some(kind));
            assert_eq!(PatternKind::parse(kind.name()), Some(kind));
        }
        let set = KindSet::of([PatternKind::Rectangle, PatternKind::BearPennant]);
        assert_eq!(KindSet::from_bits(set.bits() | (1 << 30)), set);
        assert_eq!(PatternKind::of_code(0.0), None);
    }
}
