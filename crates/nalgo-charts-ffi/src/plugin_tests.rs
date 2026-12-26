use std::sync::{Arc, Mutex};

use nalgo_charts::Chart;
use nalgo_charts::indicators::{Indicators, IndicatorsChart, NslEngine};
use nalgo_charts_lang_wasm::Engine;

use super::*;

const RIBBON: &str = include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");
const VWAP: &str = include_str!("../../nalgo-charts-indicators/indicators/vwap.nsl");
const MARKED: &str = "indicator \"M\"\noverlay\nplot chart.close \"C\" color #112233\n\
    marker chart.close > chart.open \"up\" shape square at below color #00ff00\n\
    background chart.close < chart.open color #ff0000 opacity 20%\n";
const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

// The indicator module without a browser between: the same engine its exports call
#[derive(Clone, Debug, Default)]
struct Linked(Arc<Mutex<Engine>>);

fn copy(rows: Option<Vec<f64>>, out: &mut [f64]) -> bool {
    match rows {
        Some(rows) if rows.len() == out.len() => {
            out.copy_from_slice(&rows);
            true
        }
        _ => false,
    }
}

impl IndicatorModule for Linked {
    fn compile(&self, text: &str, options: &str) -> Option<(u32, String)> {
        let (handle, checked) = self.0.lock().unwrap().compile_json(text, options);
        Some((handle, serde_json::to_string(&checked).unwrap()))
    }
    fn sessions(&self, handle: u32, numbers: &[f64], count: usize) {
        assert!(self.0.lock().unwrap().sessions(handle, numbers, count));
    }
    fn run(&self, handle: u32, bars: &[f64], closed: usize, rows: &mut [f64]) -> bool {
        copy(self.0.lock().unwrap().run(handle, bars, closed), rows)
    }
    fn push(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool {
        copy(self.0.lock().unwrap().push(handle, bar), row)
    }
    fn forming(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool {
        copy(self.0.lock().unwrap().forming(handle, bar), row)
    }
    fn again(&self, handle: u32) -> Option<u32> {
        Some(self.0.lock().unwrap().again(handle)).filter(|h| *h != 0)
    }
    fn release(&self, handle: u32) {
        self.0.lock().unwrap().drop_runner(handle);
    }
}

// A module that compiles nothing or runs nothing
#[derive(Clone, Debug)]
struct Broken(Option<(u32, &'static str)>);

impl IndicatorModule for Broken {
    fn compile(&self, _: &str, _: &str) -> Option<(u32, String)> {
        self.0.map(|(handle, answer)| (handle, answer.to_owned()))
    }
    fn sessions(&self, _: u32, _: &[f64], _: usize) {}
    fn run(&self, _: u32, _: &[f64], _: usize, _: &mut [f64]) -> bool {
        false
    }
    fn push(&self, _: u32, _: &[f64], _: &mut [f64]) -> bool {
        false
    }
    fn forming(&self, _: u32, _: &[f64], _: &mut [f64]) -> bool {
        false
    }
    fn again(&self, _: u32) -> Option<u32> {
        None
    }
    fn release(&self, _: u32) {}
}

fn bars(n: i64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let mid = 24_500.0 + (i as f64 * 0.7).sin() * 40.0;
            let step = (i % 5 - 2) as f64;
            Bar {
                time: OPEN + i * MIN,
                open: mid - step,
                high: mid + 8.0,
                low: mid - 8.0,
                close: mid + step,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect()
}

fn chart(engine: Arc<dyn IndicatorEngine>) -> Chart {
    let mut c = Chart::new("1m", MIN).with(Indicators::new(engine));
    c.resize(900.0, 600.0);
    c.load(bars(200), true);
    c.set_sessions(&[(OPEN, OPEN + 375 * MIN)]);
    c
}

fn rows(c: &Chart) -> Vec<u64> {
    let mut out = Vec::new();
    for (_, ind) in c.indicators() {
        for bar in 0..c.bars().len() {
            for plot in 0..ind.plan().plots.len() {
                out.push(ind.plot_value(plot, bar).map_or(0, f64::to_bits));
                out.push(ind.plot_color(plot, bar).map_or(0, |c| u64::from(c.r)));
            }
            let row = ind.row(bar).unwrap();
            for k in 0..ind.plan().markers.len() {
                out.push(row.marker(k).map_or(0, |(v, _)| v.to_bits()));
            }
            for k in 0..ind.plan().backgrounds.len() {
                out.push(row.background(k).map_or(0, |c| u64::from(c.r)));
            }
        }
    }
    out
}

#[test]
fn the_plugin_draws_what_the_linked_engine_draws() {
    let module = Linked::default();
    let mut linked = chart(Arc::new(NslEngine));
    let mut plugged = chart(Arc::new(PluginEngine(module.clone())));
    for c in [&mut linked, &mut plugged] {
        c.set_indicator("ribbon", RIBBON, "").unwrap();
        c.set_indicator("rsi", RSI, "{\"length\":10}").unwrap();
        c.set_indicator("vwap", VWAP, "").unwrap();
        c.set_indicator("marked", MARKED, "").unwrap();
    }
    let plans =
        |c: &Chart| -> Vec<Plan> { c.indicators().map(|(_, i)| i.plan().clone()).collect() };
    assert_eq!(plans(&linked), plans(&plugged));
    assert!(rows(&linked).iter().any(|v| *v != 0));
    assert_eq!(rows(&linked), rows(&plugged));
    for k in 1..60_i64 {
        for c in [&mut linked, &mut plugged] {
            c.tick(
                OPEN + 199 * MIN + k * 23_000,
                24_500.0 + (k % 13) as f64,
                3.0,
            );
        }
        assert_eq!(rows(&linked), rows(&plugged), "tick {k}");
    }
    assert!(plugged.remove_indicator("rsi"));
    let (reused, _) = module
        .0
        .lock()
        .unwrap()
        .compile_json(RSI, r#"{"timeframe":"1m"}"#);
    assert_eq!(reused, 2, "a removed indicator frees its runner");
}

#[test]
fn a_second_runner_repeats_the_first_from_the_start() {
    let linked: Arc<dyn IndicatorEngine> = Arc::new(NslEngine);
    let plugged: Arc<dyn IndicatorEngine> = Arc::new(PluginEngine(Linked::default()));
    for engine in [linked, plugged] {
        let mut first = engine.compile(VWAP, "1m", "").unwrap().runner;
        first.set_sessions(&[(OPEN, OPEN + 375 * MIN)], &nalgo_charts::time::Zone::UTC);
        let bars = bars(80);
        let mut whole = Vec::new();
        first.run(&bars, 80, &mut whole);
        let mut second = first.again().unwrap();
        let mut slices = Vec::new();
        for bar in &bars {
            second.push_closed(bar, &mut slices);
        }
        let bits = |rows: &[f64]| -> Vec<u64> { rows.iter().map(|v| v.to_bits()).collect() };
        assert!(whole.iter().any(|v| v.is_finite()));
        assert_eq!(bits(&slices), bits(&whole));
    }
}

#[test]
fn the_plugin_refuses_what_the_linked_engine_refuses() {
    let strategy = "strategy \"s\"\n";
    for (text, timeframe, inputs) in [
        ("indicator \"x\"\nplot nope(", "1m", ""),
        (
            "indicator \"x\"\nplot nosuch(chart.close) \"X\"\n",
            "1m",
            "",
        ),
        (strategy, "1m", ""),
        (RSI, "7q", ""),
        (RSI, "1m", "[1]"),
        (RSI, "1m", "{\"nope\":1}"),
    ] {
        let linked = NslEngine.compile(text, timeframe, inputs).unwrap_err();
        let plugged = PluginEngine(Linked::default())
            .compile(text, timeframe, inputs)
            .unwrap_err();
        match (&linked, &plugged) {
            (IndicatorError::Invalid(a), IndicatorError::Invalid(b)) => {
                assert_eq!(Json::parse(a), Json::parse(b));
            }
            _ => assert_eq!(linked, plugged),
        }
    }
}

#[test]
fn a_missing_or_failing_module_never_breaks_the_chart() {
    let unavailable = |module: Broken| {
        assert_eq!(
            PluginEngine(module).compile(RSI, "1m", "").unwrap_err(),
            IndicatorError::Unavailable
        );
    };
    unavailable(Broken(None));
    unavailable(Broken(Some((1, "not json"))));
    unavailable(Broken(Some((1, r#"{"summary":null,"width":2}"#))));
    let plan = r#"{"width":2,"summary":{"placement":"pane","plots":[{"title":"a","style":"line",
        "width":1,"color":null,"precision":null}],"hlines":[],"fills":[],"markers":[],
        "backgrounds":[]}}"#;
    let mut c = chart(Arc::new(PluginEngine(Broken(Some((1, plan))))));
    c.set_indicator("a", "", "").unwrap();
    c.tick(OPEN + 200 * MIN, 24_500.0, 1.0);
    let (_, a) = c.indicators().next().unwrap();
    assert!(a.row(c.bars().len() - 1).is_some());
    assert_eq!(a.plot_value(0, 10), None);
}
