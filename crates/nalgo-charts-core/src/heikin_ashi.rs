//! Heikin Ashi bars derived from the real bars: each open is the middle of the previous Heikin
//! Ashi body, so the series is rebuilt on a load and extended or updated in place on a tick.

use crate::bars::Bar;

/// The Heikin Ashi bar of `bar` after the Heikin Ashi bar `prev`, or the first one.
pub fn next_bar(prev: Option<&Bar>, bar: &Bar) -> Bar {
    let close = (bar.open + bar.high + bar.low + bar.close) / 4.0;
    let open = prev.map_or((bar.open + bar.close) / 2.0, |p| (p.open + p.close) / 2.0);
    Bar {
        time: bar.time,
        open,
        high: bar.high.max(open).max(close),
        low: bar.low.min(open).min(close),
        close,
        volume: bar.volume,
    }
}

/// Heikin Ashi bars of a whole series.
pub fn heikin_ashi(bars: &[Bar]) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::with_capacity(bars.len());
    for b in bars {
        let next = next_bar(out.last(), b);
        out.push(next);
    }
    out
}

/// Brings `ha` in line with `bars` after a tick: the newest bar is recomputed or appended, and
/// anything else (a load, older bars prepended) rebuilds the series.
pub fn sync(ha: &mut Vec<Bar>, bars: &[Bar]) {
    let n = bars.len();
    let same_start = ha.first().map(|b| b.time) == bars.first().map(|b| b.time);
    if !same_start || ha.len() > n || ha.len() + 1 < n {
        *ha = heikin_ashi(bars);
        return;
    }
    if ha.len() == n {
        ha.pop();
    }
    let Some(bar) = bars.last() else {
        return;
    };
    let next = next_bar(ha.last(), bar);
    ha.push(next);
}

#[cfg(test)]
#[path = "heikin_ashi_tests.rs"]
mod tests;
