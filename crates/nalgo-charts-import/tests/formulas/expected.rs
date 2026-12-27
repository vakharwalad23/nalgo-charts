//! What each script plots, worked out from the formulas.

use super::bars::{Bars, LENGTH, OPEN};
use super::formulas::*;

/// The columns of one script by plot title, and `marker n` for its markers.
pub type Expected = Vec<(&'static str, Column)>;

/// A state carried over the bars: `f` gets the bar and gives its values.
fn walk<const N: usize>(b: &Bars, mut f: impl FnMut(usize) -> [f64; N]) -> [Column; N] {
    let mut out = [const { Column::new() }; N];
    for i in 0..b.close.len() {
        for (column, v) in out.iter_mut().zip(f(i)) {
            column.push(v);
        }
    }
    out
}

/// The value of the bar at the last `yes`, counting `skip` further back.
fn last_when(yes: impl Fn(usize) -> bool, x: &[f64], skip: usize) -> Column {
    let mut seen = Vec::new();
    (0..x.len())
        .map(|i| {
            if yes(i) {
                seen.push(x[i]);
            }
            seen.iter().rev().nth(skip).copied().unwrap_or(f64::NAN)
        })
        .collect()
}

fn crossed(x: &[f64], level: f64, up: bool) -> Column {
    zip(x, &ago(x, 1), |now, last| {
        flag(if up {
            now > level && last <= level
        } else {
            now < level && last >= level
        })
    })
}

/// The turning points of a column: at least as far out as the `before` bars, further than the
/// `after` bars, known once those have closed.
fn pivots(x: &[f64], before: usize, after: usize, high: bool) -> Column {
    let sign = if high { 1.0 } else { -1.0 };
    (0..x.len())
        .map(|i| {
            if i < before + after {
                return f64::NAN;
            }
            let at = i - after;
            let v = x[at] * sign;
            let first = x[at - before..at].iter().all(|w| v >= w * sign);
            let last = x[at + 1..=i].iter().all(|w| v > w * sign);
            if first && last { x[at] } else { f64::NAN }
        })
        .collect()
}

pub fn expected(name: &str, b: &Bars) -> Expected {
    let (open, high, low, close, volume) = (&b.open, &b.high, &b.low, &b.close, &b.volume);
    let len = close.len();
    let each = |f: &dyn Fn(usize) -> f64| (0..len).map(f).collect::<Column>();
    match name {
        "rsi-bands" => {
            let r = rsi(close, 14);
            let (up, down) = (crossed(&r, 30.0, true), crossed(&r, 70.0, false));
            vec![("RSI", r), ("marker 0", up), ("marker 1", down)]
        }
        "price-pivots" => {
            let (peak, trough) = (pivots(high, 5, 3, true), pivots(low, 5, 3, false));
            let there = |x: &[f64], i: usize| !x[i].is_nan();
            vec![
                ("Last peak", last_when(|i| there(&peak, i), &peak, 0)),
                ("Last trough", last_when(|i| there(&trough, i), &trough, 0)),
                ("marker 0", map(&peak, |p| flag(!p.is_nan()))),
            ]
        }
        "squeeze-momentum" => {
            let mean = sma(close, 20);
            let (hi, lo) = (highest(high, 20), lowest(low, 20));
            let off = each(&|i| close[i] - ((hi[i] + lo[i]) / 2.0 + mean[i]) / 2.0);
            let band = map(&stdev(close, 20), |s| 2.0 * s);
            let channel = map(&sma(&true_range(b, true), 20), |r| 1.5 * r);
            vec![
                ("Momentum", regression(&off, 20, 0)),
                ("Quiet", zip(&band, &channel, |a, b| flag(a < b))),
            ]
        }
        "atr-trailing-stop" => {
            let range = atr(b, 10);
            let mut stop = f64::NAN;
            let [line, up, down] = walk(b, |i| {
                let (gap, c, last) = (3.0 * range[i], close[i], close[i.saturating_sub(1)]);
                let old = stop;
                let held = if old.is_nan() { c - gap } else { old };
                stop = if c > held && last > held {
                    held.max(c - gap)
                } else if c < held && last < held {
                    held.min(c + gap)
                } else if c > held {
                    c - gap
                } else {
                    c + gap
                };
                [
                    stop,
                    flag(c > stop && last <= old),
                    flag(c < stop && last >= old),
                ]
            });
            vec![("Stop", line), ("marker 0", up), ("marker 1", down)]
        }
        "half-trend" => {
            let (hh, ll) = (highest(high, 3), lowest(low, 3));
            let (ah, al) = (sma(high, 3), sma(low, 3));
            let (mut rising, mut edge, mut line) = (true, f64::NAN, f64::NAN);
            let [line, leg] = walk(b, |i| {
                if edge.is_nan() {
                    (edge, line) = (ll[i], ll[i]);
                } else if rising {
                    edge = edge.max(ll[i]);
                    if ah[i] < edge && close[i] < low[i - 1] {
                        (rising, edge) = (false, hh[i]);
                    } else {
                        line = line.max(edge);
                    }
                } else {
                    edge = edge.min(hh[i]);
                    if al[i] > edge && close[i] > high[i - 1] {
                        (rising, edge) = (true, ll[i]);
                    } else {
                        line = line.min(edge);
                    }
                }
                [line, if rising { 1.0 } else { -1.0 }]
            });
            vec![("Line", line), ("Leg", leg)]
        }
        "chandelier-exit" => {
            let range = atr(b, 22);
            let (hi, lo) = (highest(high, 22), lowest(low, 22));
            let (mut long, mut short, mut side) = (f64::NAN, f64::NAN, 1.0);
            let [long, short] = walk(b, |i| {
                let (under, over) = (hi[i] - 3.0 * range[i], lo[i] + 3.0 * range[i]);
                let last = close[i.saturating_sub(1)];
                let old = (long, short);
                long = if last > old.0 {
                    under.max(old.0)
                } else {
                    under
                };
                short = if last < old.1 { over.min(old.1) } else { over };
                // The first stops have none before them and are met themselves
                if close[i] > if old.1.is_nan() { short } else { old.1 } {
                    side = 1.0;
                } else if close[i] < if old.0.is_nan() { long } else { old.0 } {
                    side = -1.0;
                }
                if side > 0.0 {
                    [long, f64::NAN]
                } else {
                    [f64::NAN, short]
                }
            });
            vec![("Long exit", long), ("Short exit", short)]
        }
        "vwap-bands" => {
            let typical = b.typical();
            let (mut money, mut shares) = (0.0, 0.0);
            let [fair] = walk(b, |i| {
                if i == 0 || b.day(i) != b.day(i - 1) {
                    (money, shares) = (0.0, 0.0);
                }
                money += typical[i] * volume[i];
                shares += volume[i];
                [money / shares]
            });
            let wide = map(&stdev(close, 20), |s| 2.0 * s);
            vec![
                ("Upper", zip(&fair, &wide, |a, b| a + b)),
                ("Lower", zip(&fair, &wide, |a, b| a - b)),
                ("VWAP", fair),
            ]
        }
        "central-pivot-range" => {
            let start = |i: usize| (0..=i).rev().take_while(|j| b.day(*j) == b.day(i)).last();
            let day = |i: usize| {
                let end = start(i).filter(|s| *s > 0)?;
                let from = start(end - 1)?;
                let h = high[from..end].iter().copied().fold(f64::MIN, f64::max);
                let l = low[from..end].iter().copied().fold(f64::MAX, f64::min);
                Some((h, l, close[end - 1]))
            };
            let level = |f: &dyn Fn(f64, f64, f64) -> f64| {
                each(&|i| day(i).map_or(f64::NAN, |(h, l, c)| f(h, l, c)))
            };
            vec![
                ("Pivot", level(&|h, l, c| (h + l + c) / 3.0)),
                ("Top", level(&|h, l, c| (h + l) / 6.0 + c * 2.0 / 3.0)),
                ("Bottom", level(&|h, l, _| (h + l) / 2.0)),
            ]
        }
        "macd" => {
            let line = zip(&ema(close, 12), &ema(close, 26), |a, b| a - b);
            let signal = ema(&line, 9);
            let gap = zip(&line, &signal, |a, b| a - b);
            vec![("Histogram", gap), ("MACD", line), ("Signal", signal)]
        }
        "bollinger" => {
            let mean = sma(close, 20);
            let wide = map(&stdev(close, 20), |s| 2.0 * s);
            vec![
                ("Upper", zip(&mean, &wide, |m, w| m + w)),
                ("Lower", zip(&mean, &wide, |m, w| m - w)),
                ("Width", zip(&mean, &wide, |m, w| 2.0 * w / m)),
                (
                    "Place",
                    each(&|i| (close[i] - mean[i] + wide[i]) / (2.0 * wide[i])),
                ),
                ("Middle", mean),
            ]
        }
        "keltner" => {
            let mean = ema(close, 20);
            let full = ema(&true_range(b, true), 20);
            let plain = ema(&zip(high, low, |h, l| h - l), 20);
            let band = |r: &[f64], k: f64| zip(&mean, r, |m, r| m + k * r);
            vec![
                ("Upper", band(&full, 2.0)),
                ("Lower", band(&full, -2.0)),
                ("Upper of high less low", band(&plain, 2.0)),
                ("Lower of high less low", band(&plain, -2.0)),
                ("Middle", mean),
            ]
        }
        "donchian" => {
            let (hi, lo) = (ago(&highest(high, 20), 1), ago(&lowest(low, 20), 1));
            vec![
                ("Middle", zip(&hi, &lo, |h, l| (h + l) / 2.0)),
                ("marker 0", zip(close, &hi, |c, h| flag(c > h))),
                ("marker 1", zip(close, &lo, |c, l| flag(c < l))),
                ("Upper", hi),
                ("Lower", lo),
            ]
        }
        "supertrend" => {
            let (line, rising) = supertrend(b, 10, 3.0);
            let when = |up: bool| each(&|i| if rising[i] == up { line[i] } else { f64::NAN });
            vec![
                ("Up", when(true)),
                ("Down", when(false)),
                (
                    "marker 0",
                    each(&|i| flag(i > 0 && rising[i] && !rising[i - 1])),
                ),
            ]
        }
        "parabolic-sar" => vec![("SAR", parabolic(b, 0.02, 0.02, 0.2))],
        "directional-movement" => {
            let [plus, minus, strength] = directional(b, 14);
            vec![("Plus", plus), ("Minus", minus), ("ADX", strength)]
        }
        "stochastic" => {
            let k = sma(&stochastic(close, high, low, 14), 3);
            let r = rsi(close, 14);
            vec![
                ("D", sma(&k, 3)),
                ("K", k),
                ("Of the RSI", stochastic(&r, &r, &r, 14)),
            ]
        }
        "cci" => vec![("CCI", cci(b, 20))],
        "williams-r" => {
            let r = map(&stochastic(close, high, low, 14), |k| k - 100.0);
            vec![("Average", ema(&r, 9)), ("Percent R", r)]
        }
        "money-flow" => vec![("MFI", money_flow_index(b, 14))],
        "on-balance-volume" => {
            let total = on_balance(b);
            vec![
                // The first bar has no close before it to take a side from
                (
                    "Built in",
                    each(&|i| if i == 0 { f64::NAN } else { total[i] }),
                ),
                ("Written out", total),
                ("Accumulation", accumulation(b)),
            ]
        }
        "aroon" => {
            let line = |bars: Column| map(&bars, |n| 100.0 * (25.0 - n) / 25.0);
            let up = line(since_extreme(high, 26, |a, b| a > b));
            let down = line(since_extreme(low, 26, |a, b| a < b));
            vec![
                ("Difference", zip(&up, &down, |u, d| u - d)),
                ("Up", up),
                ("Down", down),
            ]
        }
        "hull-average" => {
            let hull = wma(&zip(&wma(close, 8), &wma(close, 16), |h, f| 2.0 * h - f), 4);
            vec![("Built in", hull.clone()), ("Written out", hull)]
        }
        "average-ribbon" => {
            let mid = zip(high, low, |h, l| (h + l) / 2.0);
            let four = each(&|i| (open[i] + high[i] + low[i] + close[i]) / 4.0);
            let twice = each(&|i| (high[i] + low[i] + 2.0 * close[i]) / 4.0);
            let by_volume = |x: &[f64]| {
                let money = sum(&zip(x, volume, |x, v| x * v), 10);
                zip(&money, &sum(volume, 10), |m, v| m / v)
            };
            vec![
                ("Ten", ema(close, 10)),
                ("Twenty", ema(close, 20)),
                ("Thirty", ema(close, 30)),
                ("Simple", sma(&mid, 10)),
                ("Wilder", wilder(&four, 10)),
                ("Weighted", wma(&twice, 10)),
                ("By volume", by_volume(close)),
                ("Opens by volume", by_volume(open)),
            ]
        }
        "regression-channel" => {
            let mid = regression(close, 50, 0);
            let wide = map(&stdev(close, 50), |s| 2.0 * s);
            vec![
                ("Upper", zip(&mid, &wide, |m, w| m + w)),
                ("Lower", zip(&mid, &wide, |m, w| m - w)),
                ("Line", mid),
                ("Line some bars back", regression(close, 50, 2)),
            ]
        }
        "momentum" => {
            let then = ago(close, 10);
            let change = zip(close, &then, |a, b| a - b);
            vec![
                ("Rate of change", zip(&change, &then, |c, t| 100.0 * c / t)),
                ("Momentum", change.clone()),
                ("Change", change.clone()),
                ("Written out", change),
            ]
        }
        "run-counter" => {
            let (mut run, mut longest) = (0.0_f64, 0.0_f64);
            let [run, longest] = walk(b, |i| {
                let step = if i == 0 { 0.0 } else { close[i] - close[i - 1] };
                run = if step == 0.0 {
                    0.0
                } else if run * step > 0.0 {
                    run + step.signum()
                } else {
                    step.signum()
                };
                longest = longest.max(run.abs());
                [run, longest]
            });
            vec![
                (
                    "Against two bars ago",
                    zip(&run, &ago(&run, 2), |a, b| a - b),
                ),
                ("Run", run),
                ("Longest", longest),
                ("Bar", each(&|i| (i % 5) as f64)),
            ]
        }
        "weighted-loop" => vec![("Loop", wma(close, 8)), ("Built in", wma(close, 8))],
        "functions" => {
            let typical = b.typical();
            let (mean, dev) = (sma(&typical, 20), stdev(&typical, 20));
            let z = each(&|i| (typical[i] - mean[i]) / dev[i]);
            vec![
                ("Side", map(&z, |z| flag(z > 1.0) - flag(z < -1.0))),
                ("Most", highest(&z, 10)),
                ("Least", lowest(&z, 10)),
                ("Score", z),
            ]
        }
        "windows" => {
            let v = variance(close, 12);
            let sample = map(&v, |v| v * 12.0 / 11.0);
            let trend = |up: bool| {
                each(&|i| {
                    flag(
                        i >= 3
                            && (i - 2..=i).all(|j| {
                                close[j] != close[j - 1] && (close[j] > close[j - 1]) == up
                            }),
                    )
                })
            };
            let mean = ema(close, 12);
            let over = zip(close, &mean, |c, m| c - m);
            let cross = zip(&over, &ago(&over, 1), |now, last| {
                flag((now > 0.0 && last <= 0.0) || (now < 0.0 && last >= 0.0))
            });
            let up_bar = |i: usize| close[i] > open[i];
            let at = each(&|i| i as f64);
            vec![
                ("Sum", sum(volume, 12)),
                ("Sample deviation", map(&sample, f64::sqrt)),
                ("Sample variance", sample),
                ("Variance", v),
                ("Correlation", correlation(close, volume, 12)),
                (
                    "Range",
                    zip(&highest(close, 12), &lowest(close, 12), |h, l| h - l),
                ),
                ("Rising", trend(true)),
                ("Falling", trend(false)),
                (
                    "Since an up bar",
                    zip(&at, &last_when(up_bar, &at, 0), |i, j| i - j),
                ),
                ("Third last up bar", last_when(up_bar, high, 2)),
                ("True range", true_range(b, false)),
                ("Average true range", atr(b, 12)),
                ("Cross", cross),
            ]
        }
        "arithmetic" => {
            let d = zip(close, open, |c, o| c - o);
            let of = |f: fn(f64) -> f64| map(&d, f);
            vec![
                ("Rounded", of(|d| (d.abs() + 0.5).floor().copysign(d))),
                ("Floor and ceiling", of(|d| d.floor() + d.ceil())),
                ("Whole part", of(f64::trunc)),
                ("Signed root", of(|d| d.abs().sqrt().copysign(d))),
                (
                    "Logs",
                    each(&|i| close[i].ln() - close[i].log10() + (d[i] / 10.0).exp()),
                ),
                ("Power", of(|d| d * d + std::f64::consts::PI)),
                ("Remainder", of(|d| d % 3.0)),
                ("Of three", zip(high, low, |h, l| h - l)),
                (
                    "Replaced",
                    map(&ago(close, 3), |c| if c.is_nan() { -1.0 } else { c }),
                ),
                ("Missing", each(&|i| flag(i < 3))),
                ("Last there", last_when(|i| d[i] > 0.0, &d, 0)),
            ]
        }
        "hourly-average" => {
            // Hours and days run from the open of the session, and the last bar of one already
            // reads it as closed
            let end = |i: usize| b.time[i] % 86_400 - OPEN + 300;
            let hours: Vec<usize> = (0..len)
                .filter(|i| end(*i) % 3600 == 0 || end(*i) == LENGTH)
                .collect();
            let days: Vec<usize> = (0..len).filter(|i| end(*i) == LENGTH).collect();
            let closes: Column = hours.iter().map(|i| close[*i]).collect();
            let tops = highest(high, 78);
            let tops: Column = days.iter().map(|i| tops[*i]).collect();
            let latest = |ends: &[usize], x: &[f64], i: usize| {
                let k = ends.iter().rposition(|e| *e <= i);
                k.map_or(f64::NAN, |k| x[k])
            };
            let mean = sma(&closes, 4);
            vec![
                ("Hourly", each(&|i| latest(&hours, &mean, i))),
                ("High of the last day", each(&|i| latest(&days, &tops, i))),
            ]
        }
        "drawing-objects" => vec![("Average", ema(close, 9))],
        _ => panic!("no expected values for {name}"),
    }
}
