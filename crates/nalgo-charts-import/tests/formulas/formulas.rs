//! The published formulas, each worked out over whole columns from its definition. Nothing here is
//! shared with the language, whose functions work bar by bar. A missing value is NaN.

use super::bars::Bars;

pub type Column = Vec<f64>;

const NA: f64 = f64::NAN;

/// One value per bar from the values at that bar.
pub fn zip(a: &[f64], b: &[f64], f: impl Fn(f64, f64) -> f64) -> Column {
    a.iter().zip(b).map(|(a, b)| f(*a, *b)).collect()
}

pub fn map(x: &[f64], f: impl Fn(f64) -> f64) -> Column {
    x.iter().map(|v| f(*v)).collect()
}

/// One or zero, as a script plots a condition.
pub fn flag(yes: bool) -> f64 {
    f64::from(u8::from(yes))
}

/// The value `n` bars ago.
pub fn ago(x: &[f64], n: usize) -> Column {
    (0..x.len())
        .map(|i| if i < n { NA } else { x[i - n] })
        .collect()
}

/// `f` over each full window of `n` values, oldest first; missing until every value is there.
pub fn window(x: &[f64], n: usize, f: impl Fn(&[f64]) -> f64) -> Column {
    (0..x.len())
        .map(|i| match (i + 1).checked_sub(n) {
            Some(from) if x[from..=i].iter().all(|v| !v.is_nan()) => f(&x[from..=i]),
            _ => NA,
        })
        .collect()
}

pub fn sum(x: &[f64], n: usize) -> Column {
    window(x, n, |w| w.iter().sum())
}

pub fn sma(x: &[f64], n: usize) -> Column {
    window(x, n, |w| w.iter().sum::<f64>() / n as f64)
}

/// Weights 1 to n, the newest value the heaviest.
pub fn wma(x: &[f64], n: usize) -> Column {
    window(x, n, |w| {
        let weights = (n * (n + 1)) as f64 / 2.0;
        w.iter()
            .enumerate()
            .map(|(i, v)| (i + 1) as f64 * v)
            .sum::<f64>()
            / weights
    })
}

pub fn highest(x: &[f64], n: usize) -> Column {
    window(x, n, |w| {
        w.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    })
}

pub fn lowest(x: &[f64], n: usize) -> Column {
    window(x, n, |w| w.iter().copied().fold(f64::INFINITY, f64::min))
}

/// The variance of a whole population.
pub fn variance(x: &[f64], n: usize) -> Column {
    window(x, n, |w| {
        let mean = w.iter().sum::<f64>() / n as f64;
        w.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64
    })
}

pub fn stdev(x: &[f64], n: usize) -> Column {
    map(&variance(x, n), f64::sqrt)
}

/// `last += share * (x - last)`, started with the average of the first `n` values.
fn smooth(x: &[f64], n: usize, share: f64) -> Column {
    let first = x.iter().position(|v| !v.is_nan()).unwrap_or(x.len());
    let mut out = vec![NA; x.len()];
    let start = first + n - 1;
    if start < x.len() {
        out[start] = x[first..=start].iter().sum::<f64>() / n as f64;
        for i in start + 1..x.len() {
            out[i] = out[i - 1] + share * (x[i] - out[i - 1]);
        }
    }
    out
}

pub fn ema(x: &[f64], n: usize) -> Column {
    smooth(x, n, 2.0 / (n as f64 + 1.0))
}

/// Wilder's average, which gives a new value one part in `n`.
pub fn wilder(x: &[f64], n: usize) -> Column {
    smooth(x, n, 1.0 / n as f64)
}

/// The least squares line over `n` values, read `back` bars before its end.
pub fn regression(x: &[f64], n: usize, back: usize) -> Column {
    window(x, n, |w| {
        let mid = (n - 1) as f64 / 2.0;
        let mean = w.iter().sum::<f64>() / n as f64;
        let (mut top, mut bottom) = (0.0, 0.0);
        for (i, v) in w.iter().enumerate() {
            top += (i as f64 - mid) * (v - mean);
            bottom += (i as f64 - mid).powi(2);
        }
        mean + top / bottom * ((n - 1 - back) as f64 - mid)
    })
}

/// Pearson's correlation.
pub fn correlation(a: &[f64], b: &[f64], n: usize) -> Column {
    let both = zip(a, b, |a, b| a * b);
    let cov = zip(
        &sma(&both, n),
        &zip(&sma(a, n), &sma(b, n), |a, b| a * b),
        |ab, m| ab - m,
    );
    let spread = zip(&stdev(a, n), &stdev(b, n), |a, b| a * b);
    zip(&cov, &spread, |c, s| c / s)
}

/// The high less the low, stretched to the last close; the first bar has no last close.
pub fn true_range(b: &Bars, first: bool) -> Column {
    let start = if first { b.high[0] - b.low[0] } else { NA };
    let mut out = vec![start];
    for i in 1..b.close.len() {
        let last = b.close[i - 1];
        out.push(b.high[i].max(last) - b.low[i].min(last));
    }
    out
}

pub fn atr(b: &Bars, n: usize) -> Column {
    wilder(&true_range(b, false), n)
}

/// Wilder's relative strength index.
pub fn rsi(x: &[f64], n: usize) -> Column {
    let step = zip(x, &ago(x, 1), |a, b| a - b);
    let keep = |f: fn(f64) -> f64| map(&step, move |s| if s.is_nan() { NA } else { f(s).max(0.0) });
    let (up, down) = (wilder(&keep(|s| s), n), wilder(&keep(|s| -s), n));
    zip(&up, &down, |u, d| 100.0 * u / (u + d))
}

/// Where a value stands between the lowest low and the highest high, 0 to 100.
pub fn stochastic(x: &[f64], high: &[f64], low: &[f64], n: usize) -> Column {
    let (hi, lo) = (highest(high, n), lowest(low, n));
    (0..x.len())
        .map(|i| 100.0 * (x[i] - lo[i]) / (hi[i] - lo[i]))
        .collect()
}

pub fn cci(b: &Bars, n: usize) -> Column {
    let typical = b.typical();
    let mean = sma(&typical, n);
    let off = window(&typical, n, |w| {
        let mean = w.iter().sum::<f64>() / n as f64;
        w.iter().map(|v| (v - mean).abs()).sum::<f64>() / n as f64
    });
    (0..mean.len())
        .map(|i| (typical[i] - mean[i]) / (0.015 * off[i]))
        .collect()
}

pub fn money_flow_index(b: &Bars, n: usize) -> Column {
    let typical = b.typical();
    let flow = |sign: f64| {
        let mut out = vec![NA];
        for i in 1..typical.len() {
            let with = (typical[i] - typical[i - 1]) * sign > 0.0;
            out.push(if with { typical[i] * b.volume[i] } else { 0.0 });
        }
        sum(&out, n)
    };
    zip(&flow(1.0), &flow(-1.0), |up, down| 100.0 * up / (up + down))
}

/// Running total of the volume, signed by the direction of the close.
pub fn on_balance(b: &Bars) -> Column {
    let mut total = 0.0;
    (0..b.close.len())
        .map(|i| {
            if i > 0 && b.close[i] != b.close[i - 1] {
                total += b.volume[i] * (b.close[i] - b.close[i - 1]).signum();
            }
            total
        })
        .collect()
}

/// Running total of the volume, weighted by where the close stands in its bar.
pub fn accumulation(b: &Bars) -> Column {
    let mut total = 0.0;
    (0..b.close.len())
        .map(|i| {
            let (h, l, c) = (b.high[i], b.low[i], b.close[i]);
            if h > l {
                total += (2.0 * c - h - l) / (h - l) * b.volume[i];
            }
            total
        })
        .collect()
}

/// Bars since the extreme of the last `n`, the newest one when some are equal.
pub fn since_extreme(x: &[f64], n: usize, beats: impl Fn(f64, f64) -> bool) -> Column {
    window(x, n, |w| {
        let mut best = 0;
        for i in 1..n {
            if !beats(w[best], w[i]) {
                best = i;
            }
        }
        (n - 1 - best) as f64
    })
}

/// Wilder's plus and minus directional index and their average difference.
pub fn directional(b: &Bars, n: usize) -> [Column; 3] {
    let (mut plus, mut minus) = (vec![NA], vec![NA]);
    for i in 1..b.close.len() {
        let up = b.high[i] - b.high[i - 1];
        let down = b.low[i - 1] - b.low[i];
        plus.push(if up > down { up.max(0.0) } else { 0.0 });
        minus.push(if down > up { down.max(0.0) } else { 0.0 });
    }
    let range = atr(b, n);
    let share = |moves: &[f64]| zip(&wilder(moves, n), &range, |m, r| 100.0 * m / r);
    let (plus, minus) = (share(&plus), share(&minus));
    let apart = zip(&plus, &minus, |p, m| 100.0 * (p - m).abs() / (p + m));
    let strength = wilder(&apart, n);
    [plus, minus, strength]
}

/// Bands around the middle of the bar that only tighten until the close passes them; the line and
/// whether it stands under the price.
pub fn supertrend(b: &Bars, n: usize, factor: f64) -> (Column, Vec<bool>) {
    let range = atr(b, n);
    let len = b.close.len();
    let (mut line, mut rising) = (vec![NA; len], vec![false; len]);
    let (mut upper, mut lower) = (NA, NA);
    for i in 0..len {
        if range[i].is_nan() {
            continue;
        }
        let mid = (b.high[i] + b.low[i]) / 2.0;
        let (over, under) = (mid + factor * range[i], mid - factor * range[i]);
        let last = if i > 0 { b.close[i - 1] } else { NA };
        let was = i > 0 && rising[i - 1];
        // A band that is missing takes the new one; `max` and `min` skip NaN
        upper = if last > upper { over } else { over.min(upper) };
        lower = if last < lower {
            under
        } else {
            under.max(lower)
        };
        rising[i] = if was {
            b.close[i] >= lower
        } else {
            b.close[i] > upper
        };
        line[i] = if rising[i] { lower } else { upper };
    }
    (line, rising)
}

/// Wilder's parabolic stop: it closes in on the extreme of the leg faster with every new extreme,
/// stays outside the last two bars, and turns when the price touches it.
pub fn parabolic(b: &Bars, start: f64, step: f64, most: f64) -> Column {
    let (h, l) = (&b.high, &b.low);
    let mut rising = h[1] - h[0] > l[0] - l[1];
    let (mut stop, mut extreme) = if rising { (l[0], h[1]) } else { (h[0], l[1]) };
    let mut speed = start;
    let mut out = vec![NA, stop];
    for i in 2..h.len() {
        stop += speed * (extreme - stop);
        stop = if rising {
            stop.min(l[i - 1]).min(l[i - 2])
        } else {
            stop.max(h[i - 1]).max(h[i - 2])
        };
        let touched = if rising { l[i] < stop } else { h[i] > stop };
        if touched {
            rising = !rising;
            stop = if rising {
                extreme.min(l[i]).min(l[i - 1])
            } else {
                extreme.max(h[i]).max(h[i - 1])
            };
            extreme = if rising { h[i] } else { l[i] };
            speed = start;
        } else if (rising && h[i] > extreme) || (!rising && l[i] < extreme) {
            extreme = if rising { h[i] } else { l[i] };
            speed = (speed + step).min(most);
        }
        out.push(stop);
    }
    out
}
