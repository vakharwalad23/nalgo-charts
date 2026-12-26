//! How many updates each stateful function needs before its value exists, and before recursive
//! smoothing has settled enough to match a chart that started long ago.

use crate::catalog::Func;
use crate::indicators::candles;
use crate::ir::NodeKind;
use crate::tree::Timeframe;

/// Bound on a session's length in seconds: no session outlasts a day.
const LONGEST_SESSION: i64 = 24 * 60 * 60;

/// Bars of `sessions` full sessions at this timeframe, plus one. History loaded before a
/// mid-session start holds today's bars too, so a full previous session needs two sessions of bars.
fn session_bars(tf: Timeframe, sessions: i64) -> usize {
    match tf.intraday_seconds() {
        Some(seconds) if seconds > 0 => {
            (sessions * LONGEST_SESSION + seconds - 1) as usize / seconds as usize + 1
        }
        _ => match tf {
            Timeframe::Tick => 1,
            // A bar of several days holds as many sessions
            _ => sessions as usize,
        },
    }
}

/// Whether the function works on sessions, which a weekly or monthly bar does not show.
pub(crate) const fn needs_sessions(func: Func) -> bool {
    matches!(
        func,
        Func::Pivots
            | Func::SessionOpen
            | Func::SessionHigh
            | Func::SessionLow
            | Func::PrevSessionOpen
            | Func::PrevSessionHigh
            | Func::PrevSessionLow
            | Func::PrevSessionClose
            | Func::GapPct
            | Func::Vwap
            | Func::RangeHigh
            | Func::RangeLow
    )
}

/// Whether the function needs bars shorter than a day.
pub(crate) const fn needs_intraday(func: Func) -> bool {
    matches!(func, Func::RangeHigh | Func::RangeLow)
}

/// `(ready, settle)` in updates of the node's clock, counting from its inputs' first values.
pub(crate) fn own(kind: &NodeKind, tf: Timeframe) -> (usize, usize) {
    let (func, consts) = match kind {
        NodeKind::History(n) => return (n + 1, n + 1),
        NodeKind::Func { func, choices, .. } if candles::is_pattern(*func) => {
            let n = candles::Options::of(choices).warmup(*func);
            return (n, n);
        }
        NodeKind::Func { func, consts, .. } => (*func, consts.as_slice()),
    };
    let c = |i: usize| consts.get(i).copied().unwrap_or(1.0).max(0.0) as usize;
    let smooth = |ready: usize, n: usize| (ready, ready.max(3 * n));
    match func {
        Func::Sma
        | Func::Wma
        | Func::Stdev
        | Func::Variance
        | Func::Highest
        | Func::Lowest
        | Func::Sum
        | Func::Linreg
        | Func::LinregSlope
        | Func::Correlation
        | Func::Zscore
        | Func::Cmf
        | Func::Donchian
        | Func::Cci
        | Func::Willr
        | Func::Bbands
        | Func::Vwma
        | Func::Count => (c(0), c(0)),
        Func::Ema | Func::Rma => smooth(c(0), c(0)),
        Func::Dema => smooth(2 * c(0) - 1, 2 * c(0)),
        Func::Tema => smooth(3 * c(0) - 2, 3 * c(0)),
        Func::Hma => {
            let n = c(0);
            let r = n + (n as f64).sqrt().floor() as usize - 1;
            (r, r)
        }
        Func::Rsi | Func::Atr | Func::Natr | Func::Supertrend => smooth(c(0) + 1, c(0)),
        Func::Macd => smooth(c(1) + c(2) - 1, c(1) + c(2)),
        Func::Stoch => {
            let r = c(0) + c(2) + c(1) - 2;
            (r, r)
        }
        Func::StochRsi => smooth(c(0) + c(1) + c(2) + c(3) - 2, c(0)),
        Func::Roc
        | Func::Mom
        | Func::Change
        | Func::ChangePct
        | Func::Rising
        | Func::Falling
        | Func::Mfi
        | Func::Aroon => (c(0) + 1, c(0) + 1),
        Func::Adx => smooth(2 * c(0), 2 * c(0)),
        Func::Keltner => {
            let r = c(0).max(c(2) + 1);
            smooth(r, c(0).max(c(2)))
        }
        Func::Ichimoku => {
            let r = c(2) + c(1);
            (r, r)
        }
        Func::Tr
        | Func::Psar
        | Func::Obv
        | Func::CrossesAbove
        | Func::CrossesBelow
        | Func::Crosses => (2, 2),
        Func::Ha => (1, 10),
        // Pivots need the ATR first; the largest patterns need the long history
        Func::ChartPattern => (
            nalgo_charts_patterns::ATR_BARS + 1,
            nalgo_charts_patterns::WARMUP_BARS,
        ),
        Func::Pivots
        | Func::PrevSessionOpen
        | Func::PrevSessionHigh
        | Func::PrevSessionLow
        | Func::PrevSessionClose
        | Func::GapPct => {
            let r = session_bars(tf, 2);
            (r, r)
        }
        Func::RangeHigh
        | Func::RangeLow
        | Func::SessionOpen
        | Func::SessionHigh
        | Func::SessionLow
        | Func::Vwap => {
            let r = session_bars(tf, 1);
            (r, r)
        }
        _ => (1, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(func: Func, consts: &[f64]) -> (usize, usize) {
        let kind = NodeKind::Func {
            func,
            consts: consts.to_vec(),
            choices: Vec::new(),
        };
        own(&kind, Timeframe::Minutes { n: 5 })
    }

    #[test]
    fn lengths() {
        assert_eq!(f(Func::Sma, &[20.0]), (20, 20));
        assert_eq!(f(Func::Ema, &[20.0]), (20, 60));
        assert_eq!(f(Func::Rsi, &[14.0]), (15, 42));
        assert_eq!(f(Func::Macd, &[12.0, 26.0, 9.0]), (34, 105));
        assert_eq!(f(Func::Hma, &[16.0]), (19, 19));
        assert_eq!(own(&NodeKind::History(5), Timeframe::DAY), (6, 6));
        assert_eq!(f(Func::PrevSessionClose, &[]), (577, 577));
        assert_eq!(f(Func::RangeHigh, &[900.0]), (289, 289));
    }
}
