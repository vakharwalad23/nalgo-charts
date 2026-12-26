use nalgo_charts_time::Date;

use crate::catalog::Func;
use crate::indicators::{Bar, Input, build};
use crate::ir::{NodeKind, Value};

fn day(d: i8) -> Date {
    Date::new(2026, 10, d).ok().unwrap()
}

fn bar(o: f64, h: f64, l: f64, c: f64) -> Bar {
    Bar {
        open: o,
        high: h,
        low: l,
        close: c,
        volume: 1000.0,
        oi: None,
        session: day(5),
        open_offset: 0,
        close_offset: 300,
        start: 0,
    }
}

fn kind(func: Func, choices: &[&str]) -> NodeKind {
    NodeKind::Func {
        func,
        consts: Vec::new(),
        choices: choices.iter().map(|c| (*c).to_owned()).collect(),
    }
}

fn run(kind: &NodeKind, bars: &[Bar]) -> Vec<Value> {
    let mut node = build(kind);
    bars.iter()
        .map(|b| {
            let mut out = [Value::Na];
            node.update(
                &Input {
                    values: &[],
                    bar: Some(b),
                },
                &mut out,
            );
            out[0].clone()
        })
        .collect()
}

fn hits(values: &[Value]) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, v)| **v == Value::Bool(true))
        .map(|(i, _)| i)
        .collect()
}

fn load(csv: &str) -> Vec<Bar> {
    csv.lines()
        .skip(1)
        .map(|line| {
            let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
            bar(v[0], v[1], v[2], v[3])
        })
        .collect()
}

// TA-Lib names, the function a positive and a negative answer map to
const PARITY: &[(&str, Func, Func)] = &[
    ("CDLDOJI", Func::Doji, Func::Doji),
    ("CDLDRAGONFLYDOJI", Func::DragonflyDoji, Func::DragonflyDoji),
    (
        "CDLGRAVESTONEDOJI",
        Func::GravestoneDoji,
        Func::GravestoneDoji,
    ),
    ("CDLSPINNINGTOP", Func::SpinningTop, Func::SpinningTop),
    ("CDLHAMMER", Func::Hammer, Func::Hammer),
    (
        "CDLINVERTEDHAMMER",
        Func::InvertedHammer,
        Func::InvertedHammer,
    ),
    ("CDLMARUBOZU", Func::Marubozu, Func::Marubozu),
    ("CDLSHOOTINGSTAR", Func::ShootingStar, Func::ShootingStar),
    ("CDLHANGINGMAN", Func::HangingMan, Func::HangingMan),
    (
        "CDLENGULFING",
        Func::BullishEngulfing,
        Func::BearishEngulfing,
    ),
    ("CDLHARAMI", Func::BullishHarami, Func::BearishHarami),
    ("CDLPIERCING", Func::PiercingLine, Func::PiercingLine),
    (
        "CDLDARKCLOUDCOVER",
        Func::DarkCloudCover,
        Func::DarkCloudCover,
    ),
    ("CDLKICKING", Func::BullishKicker, Func::BearishKicker),
    ("CDLMORNINGSTAR", Func::MorningStar, Func::MorningStar),
    ("CDLEVENINGSTAR", Func::EveningStar, Func::EveningStar),
    ("CDL3INSIDE", Func::ThreeInsideUp, Func::ThreeInsideDown),
    ("CDL3OUTSIDE", Func::ThreeOutsideUp, Func::ThreeOutsideDown),
    (
        "CDL3WHITESOLDIERS",
        Func::ThreeWhiteSoldiers,
        Func::ThreeWhiteSoldiers,
    ),
    (
        "CDL3BLACKCROWS",
        Func::ThreeBlackCrows,
        Func::ThreeBlackCrows,
    ),
];

/// Bars from TA-Lib's first output on, away from bars with no range, which the detector skips
/// and TA-Lib reads.
fn compared(bars: &[Bar], i: usize) -> bool {
    let lookback = 15;
    i >= lookback && (i.saturating_sub(lookback)..=i).all(|k| bars[k].high > bars[k].low)
}

fn parity(csv: &str, expected: &str) {
    let bars = load(csv);
    let mut checked = 0;
    for line in expected.lines() {
        let mut parts = line.split_whitespace();
        let name = parts.next().unwrap();
        let signed: Vec<i64> = parts.map(|p| p.parse().unwrap()).collect();
        let &(_, up, down) = PARITY.iter().find(|(n, ..)| *n == name).unwrap();
        for (func, sign) in [(up, 1), (down, -1)] {
            let want: Vec<usize> = signed
                .iter()
                .filter(|v| up == down || v.signum() == sign)
                .map(|v| v.unsigned_abs() as usize)
                .filter(|i| compared(&bars, *i))
                .collect();
            let got: Vec<usize> = hits(&run(&kind(func, &["none", "adaptive"]), &bars))
                .into_iter()
                .filter(|i| compared(&bars, *i))
                .collect();
            assert_eq!(got, want, "{name} as {func:?}");
            checked += want.len();
        }
    }
    assert!(
        checked > 100,
        "the fixture holds patterns to compare: {checked}"
    );
}

#[test]
fn adaptive_patterns_match_ta_lib_bar_for_bar() {
    parity(
        include_str!("../../../tests/fixtures/candles-calm.csv"),
        include_str!("../../../tests/fixtures/candles-calm.expected"),
    );
    parity(
        include_str!("../../../tests/fixtures/candles-gaps.csv"),
        include_str!("../../../tests/fixtures/candles-gaps.expected"),
    );
}

// Ten quiet bars with bodies of 1 and ranges of 2 set the adaptive averages
fn quiet(n: usize, price: f64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let o = price + (i % 2) as f64 * 0.5;
            bar(o, o + 1.5, o - 0.5, o + 1.0)
        })
        .collect()
}

#[test]
fn adaptive_tweezers_and_crows_read_the_averages() {
    let mut bars = quiet(12, 100.0);
    bars.push(bar(100.0, 103.0, 99.5, 102.5));
    bars.push(bar(102.5, 103.05, 100.5, 101.0));
    let top = run(&kind(Func::TweezerTop, &["none", "adaptive"]), &bars);
    assert_eq!(
        hits(&top),
        [13],
        "highs within 5 percent of the 5-bar range"
    );
    bars.pop();
    bars.push(bar(102.5, 103.4, 100.5, 101.0));
    let apart = run(&kind(Func::TweezerTop, &["none", "adaptive"]), &bars);
    assert!(hits(&apart).is_empty(), "0.4 apart is more than 0.1");

    let mut crows = quiet(12, 110.0);
    crows.push(bar(110.0, 112.0, 109.9, 111.9));
    crows.push(bar(111.5, 111.6, 108.95, 109.0));
    crows.push(bar(110.0, 110.1, 106.95, 107.0));
    crows.push(bar(108.0, 108.1, 104.95, 105.0));
    let found = run(&kind(Func::ThreeBlackCrows, &["none", "adaptive"]), &crows);
    assert_eq!(hits(&found), [15]);
    assert_eq!(found[3], Value::Na, "too few bars before it");
}

#[test]
fn classic_profile_keeps_the_fixed_ratios_and_new_patterns_are_adaptive() {
    // A doji by its own range, but its body is not small next to recent ranges
    let mut bars = quiet(12, 100.0);
    bars.push(bar(100.0, 100.2, 99.9, 100.02));
    let classic = run(&kind(Func::Doji, &[]), &bars);
    let adaptive = run(&kind(Func::Doji, &["none", "adaptive"]), &bars);
    assert_eq!(classic[12], Value::Bool(true));
    assert_eq!(adaptive[12], Value::Bool(true));
    assert_eq!(classic[0], Value::Bool(false), "classic reads one bar");
    assert_eq!(adaptive[0], Value::Na, "adaptive waits for its averages");
    let wide_body = bar(100.0, 104.0, 96.0, 100.3);
    bars.push(wide_body);
    let classic = run(&kind(Func::Doji, &[]), &bars);
    let adaptive = run(&kind(Func::Doji, &["none", "adaptive"]), &bars);
    assert_eq!(classic[13], Value::Bool(true), "0.3 of an 8 range");
    assert_eq!(
        adaptive[13],
        Value::Bool(false),
        "0.3 is above a tenth of the 2.07 average"
    );
    let spin = run(&kind(Func::SpinningTop, &[]), &bars);
    assert_eq!(
        spin[0],
        Value::Na,
        "a new pattern uses its adaptive definition"
    );
}

#[test]
fn a_bar_with_no_range_is_skipped_by_adaptive_patterns() {
    let mut bars = quiet(12, 100.0);
    bars.push(bar(100.0, 100.0, 100.0, 100.0));
    let doji = run(&kind(Func::Doji, &["none", "adaptive"]), &bars);
    assert_eq!(doji[12], Value::Bool(false));
    let classic = run(&kind(Func::Doji, &[]), &bars);
    assert_eq!(classic[12], Value::Bool(false), "classic needs a range too");
}

fn trending(n: usize, start: f64, step: f64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let o = start + step * i as f64;
            let c = o + step * 0.8;
            bar(o, o.max(c) + 0.3, o.min(c) - 0.3, c)
        })
        .collect()
}

#[test]
fn trend_context_needs_a_fall_before_a_bullish_reversal() {
    let engulf = |bars: &mut Vec<Bar>| {
        let last = bars.last().unwrap().close;
        bars.push(bar(last + 0.5, last + 0.6, last - 1.0, last - 0.8));
        bars.push(bar(last - 1.0, last + 1.5, last - 1.1, last + 1.2));
    };
    let mut falling = trending(60, 200.0, -1.0);
    engulf(&mut falling);
    let mut rising = trending(60, 100.0, 1.0);
    engulf(&mut rising);
    let with = |bars: &[Bar], trend: &str| {
        run(&kind(Func::BullishEngulfing, &[trend]), bars)
            .last()
            .unwrap()
            .clone()
    };
    assert_eq!(with(&falling, "none"), Value::Bool(true));
    assert_eq!(with(&rising, "none"), Value::Bool(true));
    assert_eq!(with(&falling, "sma50"), Value::Bool(true));
    assert_eq!(with(&rising, "sma50"), Value::Bool(false));
    assert_eq!(
        with(&falling, "sma50_200"),
        Value::Na,
        "200 bars not seen yet"
    );
    let short = run(&kind(Func::BullishEngulfing, &["sma50"]), &falling[..40]);
    assert!(short.iter().all(|v| *v == Value::Na));
}

#[test]
fn within_session_starts_the_pattern_window_at_the_open() {
    let mut bars = vec![bar(10.0, 10.2, 8.8, 9.0)];
    let mut next = bar(8.9, 10.5, 8.7, 10.3);
    next.session = day(6);
    bars.push(next);
    let any = run(
        &kind(Func::BullishEngulfing, &["none", "classic", "any"]),
        &bars,
    );
    let session = run(
        &kind(Func::BullishEngulfing, &["none", "classic", "session"]),
        &bars,
    );
    assert_eq!(any[1], Value::Bool(true));
    assert_eq!(
        session[1],
        Value::Bool(false),
        "an overnight pair is not one pattern"
    );
}

#[test]
fn heikin_ashi_source_reads_smoothed_candles() {
    let bars: Vec<Bar> = (0..30)
        .map(|i| {
            let o = 100.0 + (i % 2) as f64 * 2.0;
            let c = 102.0 - (i % 2) as f64 * 2.0;
            bar(o, o.max(c), o.min(c), c)
        })
        .collect();
    let raw = run(
        &kind(Func::Marubozu, &["none", "classic", "any", "candles"]),
        &bars,
    );
    let ha = run(
        &kind(Func::Marubozu, &["none", "classic", "any", "heikin_ashi"]),
        &bars,
    );
    assert_eq!(hits(&raw).len(), 30, "every raw bar is all body");
    assert!(
        hits(&ha).is_empty(),
        "smoothed candles of a zigzag are all shadow"
    );
}
