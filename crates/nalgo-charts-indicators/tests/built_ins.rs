//! Every built-in indicator checks clean, keeps the canonical layout and draws.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts_indicators::{BUILT_INS, built_in};
use nalgo_charts_lang::chart::{ChartSummary, summary};
use nalgo_charts_lang::tree::Placement;
use nalgo_charts_lang::{Context, InputValues, Limits, check_text, print};

fn drawn(id: &str) -> ChartSummary {
    let text = built_in(id).unwrap_or_else(|| panic!("no {id}")).text;
    let program = check_text(text, &InputValues::new(), &Limits::default())
        .1
        .program;
    summary(&program.unwrap().chart.clone().unwrap())
}

#[test]
fn every_built_in_checks_clean_and_is_in_canonical_layout() {
    for source in BUILT_INS {
        assert!(source.text.is_ascii(), "{}", source.id);
        let (tree, compiled) = check_text(source.text, &InputValues::new(), &Limits::default());
        assert!(
            compiled.diagnostics.0.is_empty(),
            "{}: {:#?}",
            source.id,
            compiled.diagnostics
        );
        let tree = tree.unwrap_or_else(|| panic!("{} does not parse", source.id));
        assert_eq!(tree.name, source.name, "{}", source.id);
        assert_eq!(print(&tree), source.text, "{}", source.id);
    }
    let mut ids: Vec<_> = BUILT_INS.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 31);
}

#[test]
fn summaries_say_where_and_what_a_built_in_draws() {
    assert_eq!(drawn("bollinger-bands").placement, Placement::Overlay);
    let rsi = drawn("rsi-levels");
    assert_eq!(rsi.placement, Placement::Pane);
    let counts = (
        rsi.plots.len(),
        rsi.hlines.len(),
        rsi.fills.len(),
        rsi.markers.len(),
    );
    assert_eq!(counts, (1, 2, 1, 2));
    let bands = drawn("bollinger-bands");
    assert_eq!(
        (bands.plots.len(), bands.fills.len(), bands.inputs.len()),
        (3, 1, 2)
    );
}

// Five sessions of five minute bars that rise and fall, so every template settles
fn bars() -> Vec<nalgo_charts_lang::chart::ChartBar> {
    let mut out = Vec::new();
    for day in 0..5_i64 {
        let open = nalgo_charts_time::Timestamp::from_utc_datetime(
            nalgo_charts_time::date(2026, 10, 5).at(3, 45, 0, 0),
        )
        .unwrap()
            + nalgo_charts_time::days(day);
        for i in 0..75_i64 {
            let x = (day * 75 + i) as f64;
            let c = 100.0 + 10.0 * (x / 17.0).sin() + x * 0.01;
            out.push(nalgo_charts_lang::chart::ChartBar {
                time: open + nalgo_charts_time::SignedDuration::from_mins(5 * i),
                open: c - 0.3,
                high: c + 1.0 + (x / 5.0).cos().abs(),
                low: c - 1.0,
                close: c,
                volume: 1000.0 + 100.0 * (x / 3.0).sin(),
            });
        }
    }
    out
}

#[test]
fn every_template_draws_a_value_on_the_last_bar() {
    use nalgo_charts_lang::chart::{ChartRunner, Sessions};
    use nalgo_charts_lang::tree::Timeframe;
    let timeframe = Timeframe::Minutes { n: 5 };
    let bars = bars();
    for source in BUILT_INS {
        let context = Context {
            chart_timeframe: Some(timeframe),
        };
        let compiled = nalgo_charts_lang::check_text_in(
            source.text,
            &InputValues::new(),
            &Limits::default(),
            &context,
        )
        .1;
        let program = std::sync::Arc::new(compiled.program.unwrap());
        let plots = program.chart.as_ref().map_or(0, |c| c.plots.len());
        let mut runner = ChartRunner::new(program, timeframe, Sessions::default()).unwrap();
        let width = runner.width();
        let rows = runner.run(&bars, bars.len());
        let last = &rows[rows.len() - width..];
        for p in 0..plots {
            assert!(last[2 * p].is_finite(), "{} plot {p}", source.id);
        }
    }
}
