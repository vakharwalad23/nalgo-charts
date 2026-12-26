//! Every sample script translates, checks clean and plots what its formulas give, bar by bar.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod bars;
mod expected;
mod formulas;

use std::path::Path;
use std::sync::Arc;

use bars::Bars;
use formulas::Column;
use nalgo_charts_import::translate;
use nalgo_charts_lang::chart::{ChartRunner, ChartSummary, summary};
use nalgo_charts_lang::compile::{Context, InputValues, Limits, check_text_in};
use nalgo_charts_lang::tree::Timeframe;

fn scripts() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts");
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .map(|p| {
            let name = p.file_stem().unwrap().to_str().unwrap().to_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    all.sort();
    all
}

/// The columns a translated script draws, named as `expected` names them.
fn drawn(name: &str, text: &str, bars: &Bars) -> Vec<(String, Column)> {
    let tf = Timeframe::Minutes { n: 5 };
    let context = Context {
        chart_timeframe: Some(tf),
    };
    let (_, c) = check_text_in(text, &InputValues::new(), &Limits::default(), &context);
    assert!(
        c.diagnostics.0.is_empty(),
        "{name}: {:#?}\n{text}",
        c.diagnostics.0
    );
    let program = c.program.unwrap();
    let ChartSummary {
        plots,
        fills,
        markers,
        ..
    } = summary(program.chart.as_ref().unwrap());
    let mut runner = ChartRunner::new(Arc::new(program), tf, bars.sessions()).unwrap();
    let width = runner.width();
    let bars = bars.for_the_runner();
    let rows = runner.run(&bars, bars.len());
    let column = |at: usize| rows.iter().skip(at).step_by(width).copied();
    let first_marker = plots.len() * 2 + fills.len() * 3;
    let marked = (0..markers.len()).map(|i| {
        let there = column(first_marker + i * 2).map(|v| f64::from(u8::from(!v.is_nan())));
        (format!("marker {i}"), there.collect())
    });
    let plotted = plots
        .into_iter()
        .enumerate()
        .map(|(i, p)| (p.title, column(i * 2).collect()));
    plotted.chain(marked).collect()
}

fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
}

/// The bar from which a script is compared: a recursion whose first bars are a matter of taste, or
/// a leg whose first side is, needs some bars to forget them.
fn settled(name: &str) -> usize {
    match name {
        "parabolic-sar" | "supertrend" => 60,
        _ => 0,
    }
}

#[test]
fn scripts_plot_what_their_formulas_give() {
    let bars = Bars::load();
    let mut apart = Vec::new();
    for (name, script) in scripts() {
        let translation = translate(&script);
        assert_eq!(
            translation.dropped.is_empty(),
            name != "drawing-objects",
            "{name}: {:#?}",
            translation.dropped
        );
        let mut want = expected::expected(&name, &bars);
        for (title, got) in drawn(&name, &translation.text, &bars) {
            let at = want.iter().position(|(t, _)| *t == title);
            let (_, want) = want.remove(at.unwrap_or_else(|| panic!("{name}: {title}")));
            assert_eq!(got.len(), want.len());
            let differ: Vec<usize> = (settled(&name)..got.len())
                .filter(|i| !same(got[*i], want[*i]))
                .collect();
            if let (Some(first), Some(last)) = (differ.first(), differ.last()) {
                apart.push(format!(
                    "{name} {title}: {} bars from {first} to {last}, {} for {}",
                    differ.len(),
                    got[*first],
                    want[*first]
                ));
            }
        }
        assert!(want.is_empty(), "{name} draws no {:?}", want[0].0);
    }
    assert!(apart.is_empty(), "{apart:#?}");
}

#[test]
fn what_has_no_counterpart_is_listed() {
    let scripts = scripts();
    let (_, script) = scripts
        .iter()
        .find(|(n, _)| n == "drawing-objects")
        .unwrap();
    let dropped = translate(script).dropped;
    let what: Vec<&str> = dropped.iter().map(|d| d.what.as_str()).collect();
    assert_eq!(
        what,
        [
            "line",
            "label.new",
            "trend",
            "box.new",
            "alertcondition",
            "plot offset"
        ]
    );
}

#[test]
fn formulas_match_ta_lib() {
    let b = Bars::load();
    let c = &b.close;
    let macd = formulas::zip(&formulas::ema(c, 12), &formulas::ema(c, 26), |a, b| a - b);
    let mean = formulas::sma(c, 20);
    let dev = formulas::stdev(c, 20);
    let band = |k: f64| formulas::zip(&mean, &dev, |m, d| m + k * d);
    let aroon = |n: Column| formulas::map(&n, |n| 100.0 * (25.0 - n) / 25.0);
    let [plus, minus, strength] = formulas::directional(&b, 14);
    let change = formulas::zip(c, &formulas::ago(c, 10), |a, b| a - b);
    let ours: Vec<(&str, Column)> = vec![
        ("sma", mean.clone()),
        ("ema", formulas::ema(c, 20)),
        ("wma", formulas::wma(c, 20)),
        ("rsi", formulas::rsi(c, 14)),
        ("atr", formulas::atr(&b, 14)),
        ("tr", formulas::true_range(&b, false)),
        ("macd_signal", formulas::ema(&macd, 9)),
        ("macd", macd),
        ("bb_upper", band(2.0)),
        ("bb_lower", band(-2.0)),
        (
            "aroon_up",
            aroon(formulas::since_extreme(&b.high, 26, |a, b| a > b)),
        ),
        (
            "aroon_down",
            aroon(formulas::since_extreme(&b.low, 26, |a, b| a < b)),
        ),
        ("stoch", formulas::stochastic(c, &b.high, &b.low, 14)),
        ("cci", formulas::cci(&b, 20)),
        (
            "willr",
            formulas::map(&formulas::stochastic(c, &b.high, &b.low, 14), |k| k - 100.0),
        ),
        ("mfi", formulas::money_flow_index(&b, 14)),
        // TA-Lib starts the total with the volume of the first bar
        (
            "obv",
            formulas::map(&formulas::on_balance(&b), |v| v + b.volume[0]),
        ),
        ("ad", formulas::accumulation(&b)),
        ("plus_di", plus),
        ("minus_di", minus),
        ("adx", strength),
        ("sar", formulas::parabolic(&b, 0.02, 0.02, 0.2)),
        ("variance", formulas::variance(c, 12)),
        ("linreg", formulas::regression(c, 50, 0)),
        ("correlation", formulas::correlation(c, &b.volume, 12)),
        (
            "roc",
            formulas::zip(&change, &formulas::ago(c, 10), |d, t| 100.0 * d / t),
        ),
        ("momentum", change),
    ];
    let mut lines = include_str!("../fixtures/ta-lib.csv").lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    let rows: Vec<Vec<f64>> = lines
        .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
        .collect();
    assert_eq!(ours.len(), names.len());
    let mut apart = Vec::new();
    for (name, column) in ours {
        let at = names.iter().position(|n| *n == name).unwrap();
        for (row, mine) in rows.iter().zip(&column[column.len() - rows.len()..]) {
            // Ten digits are kept in the file
            if (row[at] - mine).abs() > 1e-8 * (1.0 + row[at].abs()) {
                apart.push(format!("{name}: {} for {mine}", row[at]));
            }
        }
    }
    assert!(apart.is_empty(), "{apart:#?}");
}
