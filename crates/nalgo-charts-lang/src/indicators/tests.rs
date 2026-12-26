use nalgo_charts_time::Date;

use super::*;
use crate::catalog::{FUNCTIONS, ParamKind};
use crate::compile::warmup_of;
use crate::tree::Timeframe;

fn day(d: u8) -> Date {
    Date::new(2026, 10, d).unwrap()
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
        close_offset: 300_000,
        start: 0,
    }
}

fn wave(i: usize) -> Bar {
    let x = i as f64;
    let close = 100.0 + (x * 0.37).sin() * 5.0 + (x * 0.11).cos() * 3.0 + x * 0.01;
    let open =
        100.0 + ((x - 1.0) * 0.37).sin() * 5.0 + ((x - 1.0) * 0.11).cos() * 3.0 + (x - 1.0) * 0.01;
    let mut b = bar(
        open,
        open.max(close) + 0.5 + (x * 0.7).sin().abs(),
        open.min(close) - 0.5,
        close,
    );
    b.volume = 1000.0 + (i % 7) as f64 * 100.0;
    b.open_offset = (i as i64) * 300_000;
    b.close_offset = b.open_offset + 300_000;
    b
}

fn func(f: Func, consts: &[f64]) -> NodeKind {
    NodeKind::Func {
        func: f,
        consts: consts.to_vec(),
        choices: Vec::new(),
    }
}

fn run(kind: &NodeKind, values: &[f64], outputs: usize) -> Vec<Vec<Value>> {
    let mut node = build(kind);
    values
        .iter()
        .map(|x| {
            let mut out = vec![Value::Na; outputs];
            node.update(
                &Input {
                    values: &[Value::Num(*x)],
                    bar: None,
                },
                &mut out,
            );
            out
        })
        .collect()
}

fn nums(rows: &[Vec<Value>], i: usize) -> Vec<Option<f64>> {
    rows.iter()
        .map(|r| r[i].num().map(|v| (v * 1e9).round() / 1e9))
        .collect()
}

#[test]
fn moving_averages() {
    let x = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert_eq!(
        nums(&run(&func(Func::Sma, &[3.0]), &x, 1), 0),
        [None, None, Some(2.0), Some(3.0), Some(4.0)]
    );
    assert_eq!(
        nums(&run(&func(Func::Ema, &[3.0]), &x, 1), 0),
        [None, None, Some(2.0), Some(3.0), Some(4.0)]
    );
    let wma = nums(&run(&func(Func::Wma, &[3.0]), &x, 1), 0);
    assert_eq!(wma[2], Some((14.0f64 / 6.0 * 1e9).round() / 1e9));
    let rma = nums(&run(&func(Func::Rma, &[2.0]), &[2.0, 4.0, 8.0], 1), 0);
    assert_eq!(rma, [None, Some(3.0), Some(5.5)]);
}

#[test]
fn rsi_follows_wilder() {
    let rows = run(&func(Func::Rsi, &[2.0]), &[1.0, 2.0, 3.0, 2.0, 3.0], 1);
    assert_eq!(
        nums(&rows, 0),
        [None, None, Some(100.0), Some(50.0), Some(75.0)]
    );
    let flat = run(&func(Func::Rsi, &[2.0]), &[5.0, 5.0, 5.0], 1);
    assert_eq!(nums(&flat, 0)[2], Some(50.0));
}

#[test]
fn deviation_and_bands() {
    let x = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    assert_eq!(
        nums(&run(&func(Func::Stdev, &[8.0]), &x, 1), 0)[7],
        Some(2.0)
    );
    let bands = run(&func(Func::Bbands, &[8.0, 2.0]), &x, 5);
    assert_eq!(bands[7][0], Value::Num(9.0));
    assert_eq!(bands[7][1], Value::Num(5.0));
    assert_eq!(bands[7][2], Value::Num(1.0));
    assert_eq!(bands[7][4], Value::Num(1.0));
    let z = nums(&run(&func(Func::Zscore, &[8.0]), &x, 1), 0);
    assert_eq!(z[7], Some(2.0));
}

#[test]
fn macd_hist_is_line_minus_signal() {
    let x: Vec<f64> = (0..80).map(|i| wave(i).close).collect();
    let rows = run(&func(Func::Macd, &[12.0, 26.0, 9.0]), &x, 3);
    let last = &rows[79];
    let (l, s, h) = (
        last[0].num().unwrap(),
        last[1].num().unwrap(),
        last[2].num().unwrap(),
    );
    assert!((l - s - h).abs() < 1e-9);
}

#[test]
fn series_operations() {
    let rows = run(&func(Func::Highest, &[3.0]), &[1.0, 5.0, 2.0, 1.0, 0.0], 1);
    assert_eq!(
        nums(&rows, 0),
        [None, None, Some(5.0), Some(5.0), Some(2.0)]
    );
    let rows = run(&func(Func::ChangePct, &[1.0]), &[100.0, 110.0, 0.0, 5.0], 1);
    assert_eq!(nums(&rows, 0), [None, Some(0.1), Some(-1.0), None]);
    let rows = run(&NodeKind::History(2), &[1.0, 2.0, 3.0, 4.0], 1);
    assert_eq!(nums(&rows, 0), [None, None, Some(1.0), Some(2.0)]);
    let rows = run(&func(Func::Linreg, &[4.0]), &[1.0, 3.0, 5.0, 7.0], 1);
    assert_eq!(nums(&rows, 0)[3], Some(7.0));
    let rows = run(&func(Func::LinregSlope, &[4.0]), &[1.0, 3.0, 5.0, 7.0], 1);
    assert_eq!(nums(&rows, 0)[3], Some(2.0));
    let rows = run(&func(Func::Cum, &[]), &[1.0, 2.0], 1);
    assert_eq!(nums(&rows, 0), [Some(1.0), Some(3.0)]);
}

fn two(kind: &NodeKind, pairs: &[(Value, Value)]) -> Vec<Value> {
    let mut node = build(kind);
    pairs
        .iter()
        .map(|(a, b)| {
            let mut out = vec![Value::Na];
            node.update(
                &Input {
                    values: &[a.clone(), b.clone()],
                    bar: None,
                },
                &mut out,
            );
            out.remove(0)
        })
        .collect()
}

#[test]
fn crossings_conditions_and_correlation() {
    let n = |x: f64| Value::Num(x);
    let rows = two(
        &func(Func::CrossesAbove, &[]),
        &[
            (n(1.0), n(2.0)),
            (n(2.0), n(2.0)),
            (n(3.0), n(2.0)),
            (n(4.0), n(2.0)),
        ],
    );
    assert_eq!(
        rows,
        [
            Value::Na,
            Value::Bool(false),
            Value::Bool(true),
            Value::Bool(false)
        ]
    );
    let rows = two(
        &func(Func::Crosses, &[]),
        &[(n(3.0), n(2.0)), (n(1.0), n(2.0))],
    );
    assert_eq!(rows[1], Value::Bool(true));
    let b = |x: bool| Value::Bool(x);
    let rows = two(
        &func(Func::BarsSince, &[]),
        &[
            (b(false), Value::Na),
            (b(true), Value::Na),
            (b(false), Value::Na),
        ],
    );
    assert_eq!(rows, [Value::Na, n(0.0), n(1.0)]);
    let rows = two(
        &func(Func::ValueWhen, &[1.0]),
        &[
            (b(true), n(5.0)),
            (b(false), n(6.0)),
            (b(true), n(7.0)),
            (b(true), n(8.0)),
        ],
    );
    assert_eq!(rows, [Value::Na, Value::Na, n(5.0), n(7.0)]);
    let rows = two(
        &func(Func::Count, &[2.0]),
        &[
            (b(true), Value::Na),
            (b(true), Value::Na),
            (b(false), Value::Na),
        ],
    );
    assert_eq!(rows, [Value::Na, n(2.0), n(1.0)]);
    let rows = two(
        &func(Func::Correlation, &[3.0]),
        &[(n(1.0), n(-1.0)), (n(2.0), n(-2.0)), (n(4.0), n(-4.0))],
    );
    assert_eq!(rows[2].num().map(|v| v.round()), Some(-1.0));
}

fn bars(kind: &NodeKind, input: &[Bar], outputs: usize) -> Vec<Vec<Value>> {
    let mut node = build(kind);
    input
        .iter()
        .map(|b| {
            let mut out = vec![Value::Na; outputs];
            node.update(
                &Input {
                    values: &[],
                    bar: Some(b),
                },
                &mut out,
            );
            out
        })
        .collect()
}

#[test]
fn bar_indicators() {
    let steady: Vec<Bar> = (0..20)
        .map(|i| {
            let c = 100.0 + i as f64;
            bar(c - 0.5, c + 1.0, c - 1.0, c)
        })
        .collect();
    let atr = bars(&func(Func::Atr, &[3.0]), &steady, 1);
    assert_eq!(nums(&atr, 0)[3], Some(2.0));
    assert_eq!(nums(&atr, 0)[2], None);
    let st = bars(&func(Func::Supertrend, &[3.0, 3.0]), &steady, 2);
    assert_eq!(st[19][1], Value::Num(1.0));
    let sar = bars(&func(Func::Psar, &[0.02, 0.02, 0.2]), &steady, 1);
    assert!(sar[19][0].num().unwrap() < steady[19].low);
    let doji = bars(&func(Func::Doji, &[]), &[bar(10.0, 11.0, 9.0, 10.05)], 1);
    assert_eq!(doji[0][0], Value::Bool(true));
    let engulf = bars(
        &func(Func::BullishEngulfing, &[]),
        &[bar(10.0, 10.2, 8.8, 9.0), bar(8.9, 10.5, 8.7, 10.3)],
        1,
    );
    assert_eq!(engulf[1][0], Value::Bool(true));
}

#[test]
fn sessions_restart_and_roll_over() {
    let mut first = bar(100.0, 110.0, 90.0, 105.0);
    first.open_offset = 0;
    let mut second = bar(105.0, 108.0, 101.0, 102.0);
    second.open_offset = 300_000;
    second.close_offset = 600_000;
    let mut next = bar(103.0, 104.0, 99.0, 100.0);
    next.session = day(6);
    let input = [first, second, next];
    let pivots = bars(
        &NodeKind::Func {
            func: Func::Pivots,
            consts: vec![],
            choices: vec!["classic".into()],
        },
        &input,
        7,
    );
    assert_eq!(pivots[1][0], Value::Na);
    let p: f64 = (110.0 + 90.0 + 102.0) / 3.0;
    assert_eq!(
        pivots[2][0].num().map(|v| (v * 1e9).round()),
        Some((p * 1e9).round())
    );
    let high = bars(&func(Func::SessionHigh, &[]), &input, 1);
    assert_eq!(nums(&high, 0), [Some(110.0), Some(110.0), Some(104.0)]);
    let range = bars(&func(Func::RangeHigh, &[600.0]), &input, 1);
    assert_eq!(nums(&range, 0), [None, Some(110.0), None]);
    let mut late = second;
    late.session = day(7);
    let partial = bars(&func(Func::SessionHigh, &[]), &[late], 1);
    assert_eq!(partial[0][0], Value::Na);
}

/// The compiler's warm-up table matches when each function's outputs first exist.
#[test]
fn warmup_table_matches_first_values() {
    let data: Vec<Bar> = (0..400).map(wave).collect();
    let skip = [
        Func::BarsSince,
        Func::ValueWhen,
        Func::Pivots,
        Func::SessionOpen,
        Func::SessionHigh,
        Func::SessionLow,
        Func::PrevSessionOpen,
        Func::PrevSessionHigh,
        Func::PrevSessionLow,
        Func::PrevSessionClose,
        Func::GapPct,
        Func::Vwap,
        Func::RangeHigh,
        Func::RangeLow,
        Func::ChartPattern,
    ];
    for spec in FUNCTIONS
        .iter()
        .filter(|f| f.stateful && !skip.contains(&f.func))
    {
        let mut consts = Vec::new();
        let mut uses_bar = false;
        let mut values = 0;
        for p in spec.params {
            match p.kind {
                ParamKind::Length => consts.push(p.default.unwrap_or(5.0)),
                ParamKind::Constant => consts.push(p.default.unwrap_or(1.0)),
                ParamKind::Series => uses_bar = true,
                _ => values += 1,
            }
        }
        let kind = NodeKind::Func {
            func: spec.func,
            consts,
            choices: Vec::new(),
        };
        let outputs = match spec.returns {
            crate::catalog::Returns::Record(f) => f.len(),
            _ => 1,
        };
        let mut node = build(&kind);
        let mut first = None;
        for (i, b) in data.iter().enumerate() {
            let mut out = vec![Value::Na; outputs];
            let inputs: Vec<Value> = (0..values)
                .map(|k| {
                    if spec.params.iter().any(|p| p.kind == ParamKind::Bool) {
                        Value::Bool(b.close > b.open)
                    } else {
                        Value::Num(b.close + k as f64 * 0.3)
                    }
                })
                .collect();
            node.update(
                &Input {
                    values: &inputs,
                    bar: uses_bar.then_some(b),
                },
                &mut out,
            );
            if first.is_none() && out.iter().all(|v| !v.is_na()) {
                first = Some(i + 1);
            }
        }
        let (ready, _) = warmup_of(&kind, Timeframe::Minutes { n: 5 });
        assert_eq!(first, Some(ready), "{}", spec.name);
    }
}

#[test]
fn parabolic_sar_matches_ta_lib_once_both_have_turned() {
    let input: Vec<Bar> = include_str!("../../tests/fixtures/candles-calm.csv")
        .lines()
        .skip(1)
        .map(|line| {
            let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
            bar(v[0], v[1], v[2], v[3])
        })
        .collect();
    let want: Vec<Option<f64>> = include_str!("../../tests/fixtures/sar.expected")
        .lines()
        .map(|v| v.parse().ok())
        .collect();
    let got = bars(&func(Func::Psar, &[0.02, 0.02, 0.2]), &input, 1);
    let same = |i: usize| match (got[i][0].num(), want[i]) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-9 * b.abs(),
        (a, b) => a.is_none() && b.is_none(),
    };
    // The two pick the first side by different rules, so they agree from the first shared turn on
    let last_apart = (0..input.len()).rev().find(|i| !same(*i));
    assert!(last_apart.is_none_or(|i| i < 50), "{last_apart:?}");
}
