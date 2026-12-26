//! A candle pattern node: the definition the profile picks, the trend leading into the pattern,
//! whether the pattern may start in an earlier session, and the candles it reads.

use super::window::Window;
use super::{adaptive, classic};
use crate::catalog::Func;
use crate::indicators::{Bar, Indicator, Input, set_bool};
use crate::ir::Value;

/// Which shape thresholds a pattern uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Profile {
    /// Fixed ratios of each bar's own range.
    Classic,
    /// Ratios of averages over the previous bars (TA-Lib's candle settings).
    Adaptive,
}

/// The trend a reversal pattern needs before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrendRule {
    /// No trend check.
    None,
    /// Close below (above) its 50-bar average.
    Sma50,
    /// Also the 50-bar average below (above) the 200-bar average.
    Sma50And200,
}

/// The options of a pattern call, read from its choice arguments in catalog order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    pub trend: TrendRule,
    pub profile: Profile,
    pub same_session: bool,
    pub heikin_ashi: bool,
}

impl Options {
    /// Reads `trend`, `profile`, `within` and `source`; a missing choice takes its default.
    pub(crate) fn of(choices: &[String]) -> Self {
        let pick = |i: usize| choices.get(i).map(String::as_str);
        Self {
            trend: match pick(0) {
                Some("sma50") => TrendRule::Sma50,
                Some("sma50_200") => TrendRule::Sma50And200,
                _ => TrendRule::None,
            },
            profile: match pick(1) {
                Some("adaptive") => Profile::Adaptive,
                _ => Profile::Classic,
            },
            same_session: pick(2) == Some("session"),
            heikin_ashi: pick(3) == Some("heikin_ashi"),
        }
    }

    /// Bars of history before the first value: the pattern's reads, the trend averages before it.
    pub(crate) fn warmup(&self, func: Func) -> usize {
        let reads = self.reads(func);
        let trend = match self.trend {
            TrendRule::None => 0,
            TrendRule::Sma50 => TREND_FAST + span(self.profile, func),
            TrendRule::Sma50And200 => TREND_SLOW + span(self.profile, func),
        };
        reads.max(trend)
    }

    fn reads(&self, func: Func) -> usize {
        if self.classic(func) {
            classic::reads(func)
        } else {
            adaptive::reads(func)
        }
    }

    fn classic(&self, func: Func) -> bool {
        self.profile == Profile::Classic && classic::has(func)
    }
}

/// Length of the fast trend average.
const TREND_FAST: usize = 50;
/// Length of the slow trend average.
const TREND_SLOW: usize = 200;
/// Trend states kept: one per bar of the longest pattern plus the bar before it.
const TREND_KEEP: usize = 5;

/// What a pattern says about the move after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reversal {
    /// Turns a fall up, so it needs a downtrend before it.
    Up,
    /// Turns a rise down, so it needs an uptrend before it.
    Down,
    /// Continuation or indecision: the trend is not checked.
    Neither,
}

/// Which trend a pattern reverses.
pub(crate) const fn reversal(func: Func) -> Reversal {
    match func {
        Func::DragonflyDoji
        | Func::Hammer
        | Func::InvertedHammer
        | Func::BullishEngulfing
        | Func::BullishHarami
        | Func::PiercingLine
        | Func::TweezerBottom
        | Func::BullishKicker
        | Func::MorningStar
        | Func::ThreeInsideUp
        | Func::ThreeOutsideUp => Reversal::Up,
        Func::GravestoneDoji
        | Func::ShootingStar
        | Func::HangingMan
        | Func::BearishEngulfing
        | Func::BearishHarami
        | Func::DarkCloudCover
        | Func::TweezerTop
        | Func::BearishKicker
        | Func::EveningStar
        | Func::ThreeInsideDown
        | Func::ThreeOutsideDown => Reversal::Down,
        _ => Reversal::Neither,
    }
}

fn span(profile: Profile, func: Func) -> usize {
    if profile == Profile::Classic && classic::has(func) {
        classic::reads(func)
    } else {
        adaptive::span(func)
    }
}

/// Direction of the trend at one bar; `None` while the averages fill.
type Trend = Option<std::cmp::Ordering>;

/// Running simple averages of the close, for the trend before a pattern.
#[derive(Clone, Debug)]
struct TrendTrack {
    rule: TrendRule,
    closes: Box<[f64]>,
    next: usize,
    seen: usize,
    fast_sum: f64,
    slow_sum: f64,
    states: [Trend; TREND_KEEP],
}

impl TrendTrack {
    fn new(rule: TrendRule) -> Self {
        let keep = match rule {
            TrendRule::None => 0,
            TrendRule::Sma50 => TREND_FAST,
            TrendRule::Sma50And200 => TREND_SLOW,
        };
        Self {
            rule,
            closes: vec![0.0; keep].into_boxed_slice(),
            next: 0,
            seen: 0,
            fast_sum: 0.0,
            slow_sum: 0.0,
            states: [None; TREND_KEEP],
        }
    }

    fn close_back(&self, back: usize) -> f64 {
        let n = self.closes.len();
        self.closes
            .get((self.next + n - 1 - back) % n)
            .copied()
            .unwrap_or(f64::NAN)
    }

    fn push(&mut self, close: f64) {
        let n = self.closes.len();
        if n == 0 {
            return;
        }
        // The closes leaving each average this bar, read before the slot is overwritten
        let leaving_fast = (self.seen >= TREND_FAST).then(|| self.close_back(TREND_FAST - 1));
        let leaving_slow =
            (self.seen >= n && self.rule == TrendRule::Sma50And200).then(|| self.close_back(n - 1));
        if let Some(slot) = self.closes.get_mut(self.next) {
            *slot = close;
        }
        self.next = (self.next + 1) % n;
        self.seen += 1;
        self.fast_sum += close - leaving_fast.unwrap_or(0.0);
        self.slow_sum += close - leaving_slow.unwrap_or(0.0);
        let fast = (self.seen >= TREND_FAST).then(|| self.fast_sum / TREND_FAST as f64);
        let slow = (self.seen >= TREND_SLOW).then(|| self.slow_sum / TREND_SLOW as f64);
        let state = match (self.rule, fast, slow) {
            (TrendRule::Sma50, Some(f), _) => close.partial_cmp(&f),
            (TrendRule::Sma50And200, Some(f), Some(s)) => {
                let price = close.partial_cmp(&f);
                let averages = f.partial_cmp(&s);
                // Both must agree, otherwise the trend is flat
                match (price, averages) {
                    (Some(a), Some(b)) if a == b => Some(a),
                    (Some(_), Some(_)) => Some(std::cmp::Ordering::Equal),
                    _ => None,
                }
            }
            _ => None,
        };
        self.states.rotate_right(1);
        self.states[0] = state;
    }

    // The trend `back` bars ago, as the pattern needs it: true when it fits, None when unknown
    fn fits(&self, back: usize, reversal: Reversal) -> Option<bool> {
        if self.rule == TrendRule::None || reversal == Reversal::Neither {
            return Some(true);
        }
        let state = self.states.get(back).copied().flatten()?;
        Some(match reversal {
            Reversal::Up => state == std::cmp::Ordering::Less,
            Reversal::Down => state == std::cmp::Ordering::Greater,
            Reversal::Neither => true,
        })
    }
}

/// A candle pattern over the last bars.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    func: Func,
    options: Options,
    window: Window,
    trend: TrendTrack,
    in_session: usize,
    session: Option<nalgo_charts_time::Date>,
    ha_prev: Option<(f64, f64)>,
}

impl Pattern {
    pub(crate) fn new(func: Func, choices: &[String]) -> Self {
        let options = Options::of(choices);
        Self {
            func,
            options,
            window: Window::default(),
            trend: TrendTrack::new(options.trend),
            in_session: 0,
            session: None,
            ha_prev: None,
        }
    }

    fn heikin_ashi(&mut self, bar: &Bar) -> Bar {
        let close = (bar.open + bar.high + bar.low + bar.close) / 4.0;
        let open = match self.ha_prev {
            Some((o, c)) => (o + c) / 2.0,
            None => (bar.open + bar.close) / 2.0,
        };
        self.ha_prev = Some((open, close));
        Bar {
            open,
            high: bar.high.max(open).max(close),
            low: bar.low.min(open).min(close),
            close,
            ..*bar
        }
    }

    fn step(&mut self, bar: &Bar) -> Option<bool> {
        self.trend.push(bar.close);
        let candle = if self.options.heikin_ashi {
            self.heikin_ashi(bar)
        } else {
            *bar
        };
        let classic = self.options.classic(self.func);
        // A bar with no range (locked at a circuit limit, a single print) has no shape to read
        if !classic && candle.high - candle.low <= 0.0 {
            return Some(false);
        }
        if self.session != Some(bar.session) {
            self.session = Some(bar.session);
            self.in_session = 0;
        }
        self.in_session += 1;
        self.window.push(candle);
        let hit = if classic {
            classic::test(self.func, &self.window)?
        } else {
            adaptive::test(self.func, &self.window)?
        };
        let span = span(self.options.profile, self.func);
        if self.options.same_session && self.in_session < span {
            return Some(false);
        }
        let trend = self.trend.fits(span, reversal(self.func))?;
        Some(hit && trend)
    }
}

impl Indicator for Pattern {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        let Some(bar) = input.bar else {
            set_bool(out, 0, None);
            return;
        };
        let value = self.step(bar);
        set_bool(out, 0, value);
    }
}
