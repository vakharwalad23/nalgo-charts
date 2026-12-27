//! A chart with every plugin, saved and put back.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::alerts::AlertsChart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::Chart;
use nalgo_charts::drawings::{DrawingStyle, DrawingsChart, parse_drawings};
use nalgo_charts::indicators::{Indicators, IndicatorsChart, NoEngine, built_in};
use nalgo_charts::json::Json;
use nalgo_charts::paint::{Recorder, Rgba};
use nalgo_charts::patterns::{PatternsChart, Scale};
use nalgo_charts::sessions::SessionsChart;
use nalgo_charts::volume_profile::VolumeProfileChart;
use rust_decimal::dec;
use std::sync::Arc;

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bar = |i: i64| {
        let mid = 100.0 + (i as f64 * 0.2).sin() * 4.0;
        Bar {
            time: OPEN + i * MIN,
            open: mid - 0.3,
            high: mid + 0.8,
            low: mid - 0.8,
            close: mid + 0.3,
            volume: 1_000.0 + i as f64,
        }
    };
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(800.0, 500.0);
    c.load((0..200).map(bar).collect(), true);
    c
}

fn used() -> Chart {
    let mut c = chart();
    let line = format!(
        r#"[{{"id":"a","tool":"segment","points":[{{"timestamp":{},"value":99.5}},{{"timestamp":{},"value":102}}],"style":{{"width":3}},"locked":true}}]"#,
        OPEN + 150 * MIN,
        OPEN + 180 * MIN
    );
    c.set_drawings(parse_drawings(&Json::parse(&line).unwrap()));
    c.set_next_style(DrawingStyle {
        color: Some(Rgba::rgb(1, 2, 3)),
        ..DrawingStyle::default()
    });
    c.set_alert("up", "Above 103", dec!(103.05), true);
    c.set_volume_profile(24);
    c.set_patterns(&[Scale::Small, Scale::Medium], 4);
    c.set_bands_visible(false);
    let text = |slug| built_in(slug).unwrap().text;
    c.set_indicator("one", text("rsi-levels"), "").unwrap();
    c.set_indicator("two", text("moving-averages"), r#"{"n1":34}"#)
        .unwrap();
    c.set_indicator_colors("two", vec![Some(Rgba::rgb(9, 8, 7)), None, None, None]);
    c.set_pane_share("one", Some(0.31));
    c
}

fn picture(c: &Chart) -> Recorder {
    let mut p = Recorder::default();
    c.render(&mut p);
    p
}

#[test]
fn a_chart_put_back_draws_and_saves_the_same() {
    let c = used();
    let state = c.save_state();
    let read = Json::parse(&state.to_string()).unwrap();
    assert_eq!(read, state);
    let mut other = chart();
    other.set_alert("gone", "", dec!(99), false);
    other
        .set_indicator("gone", built_in("rsi-levels").unwrap().text, "")
        .unwrap();
    assert!(other.restore_state(&read));
    assert_eq!(other.save_state(), state);
    assert_eq!(picture(&other).ops, picture(&c).ops);
    assert_eq!(other.history_depth(), (0, 0));
}

#[test]
fn an_empty_chart_put_back_takes_everything_off() {
    let state = chart().save_state();
    let mut c = used();
    assert!(c.restore_state(&state));
    assert_eq!(c.save_state(), state);
    assert_eq!(picture(&c).ops, picture(&chart()).ops);
}

#[test]
fn indicators_no_engine_runs_yet_are_saved_again() {
    let state = used().save_state();
    let mut c = chart().with(Indicators::new(Arc::new(NoEngine)));
    assert!(c.restore_state(&state));
    assert_eq!(c.indicators().count(), 0);
    let again = c.save_state();
    assert_eq!(again.get("plugins"), state.get("plugins"));
    c.remove_indicator("one");
    let left = c.save_state();
    let list = left.get("plugins").unwrap().get("indicators").unwrap();
    assert_eq!(list.list().unwrap().len(), 1);
}
