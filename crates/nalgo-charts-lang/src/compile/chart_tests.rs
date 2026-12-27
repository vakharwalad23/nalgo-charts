use super::*;
use crate::ir::{EdgeIr, Ex, MarkerAtIr, St};
use crate::tree::{Placement, PlotStyle, Timeframe};

const HEAD: &str = "indicator \"t\"\n";

fn compiled(text: &str, chart: Option<Timeframe>) -> Compiled {
    check_text_in(
        text,
        &InputValues::new(),
        &Limits::default(),
        &Context {
            chart_timeframe: chart,
        },
    )
    .1
}

fn codes(text: &str) -> Vec<String> {
    compiled(&format!("{HEAD}{text}"), None)
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect()
}

fn program(text: &str) -> Program {
    let c = compiled(&format!("{HEAD}{text}"), None);
    let errors: Vec<_> = c.diagnostics.0.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    c.program.unwrap()
}

fn chart(text: &str) -> ChartIr {
    program(text).chart.unwrap()
}

#[test]
fn an_indicator_reads_the_chart_and_draws_its_plots() {
    let c = chart(
        "overlay\ninput n = 20 min 2\nlet fast = ema(chart.close, n)\nplot fast \"Fast\" width 2\nplot sma(chart.close, 50) \"Slow\" color #112233 style step\n",
    );
    assert_eq!(c.placement, Placement::Overlay);
    assert_eq!(c.plots.len(), 2);
    assert_eq!(c.plots[0].title, "Fast");
    assert_eq!(c.plots[0].width, 2);
    assert_eq!(c.plots[0].fixed_color, Some(0xd4_a3_23));
    assert_eq!(c.plots[1].fixed_color, Some(0x11_22_33));
    assert_eq!(c.plots[1].style, PlotStyle::Step);
    assert_eq!(c.inputs.len(), 1);
    assert_eq!(c.inputs[0].name, "n");
    let p = program("plot chart.close \"c\"\n");
    assert_eq!(p.series.len(), 1);
    assert_eq!(p.instruments.len(), 1);
}

#[test]
fn placement_defaults_to_a_pane() {
    assert_eq!(
        chart("plot rsi(chart.close, 14) \"RSI\"\n").placement,
        Placement::Pane
    );
}

#[test]
fn lines_fills_markers_and_backgrounds_resolve() {
    let c = chart(
        "let r = rsi(chart.close, 14)\nplot r \"RSI\"\nhline 70 \"Upper\" style dashed\nhline 30 \"Lower\"\nfill \"Upper\", \"Lower\" opacity 20%\nmarker crosses_above(r, 30) \"Buy\" at below\nmarker crosses_below(r, 70) \"Sell\" shape triangle_down at above color red\nbackground r > 70 color orange\n",
    );
    assert_eq!(c.hlines.len(), 2);
    assert_eq!(c.hlines[0].value, 70.0);
    assert_eq!(c.fills.len(), 1);
    assert!(matches!(c.fills[0].from, EdgeIr::Hline(0)));
    assert!(matches!(c.fills[0].to, EdgeIr::Hline(1)));
    assert!((c.fills[0].opacity - 0.2).abs() < 1e-9);
    assert_eq!(c.markers.len(), 2);
    assert!(matches!(c.markers[0].at, MarkerAtIr::Below));
    assert_eq!(c.backgrounds.len(), 1);
}

#[test]
fn colors_come_from_hex_names_inputs_and_conditions() {
    let c = chart(
        "input up = #00ff00\nplot chart.close \"c\" color if chart.close > chart.open then up else red\n",
    );
    assert_eq!(c.plots[0].fixed_color, None);
    assert_eq!(c.inputs[0].ty, "color");
    let mut inputs = InputValues::new();
    inputs.insert("up".into(), serde_json::json!("pink"));
    let text = format!("{HEAD}input up = #00ff00\nplot chart.close \"c\" color up\n");
    let c = check_text(&text, &inputs, &Limits::default()).1;
    assert!(
        c.diagnostics.0.iter().any(|d| d.is_error()),
        "{:?}",
        c.diagnostics
    );
}

#[test]
fn higher_timeframes_must_be_whole_multiples_of_the_chart() {
    let text = format!("{HEAD}series h = chart every 15m\nplot h.close \"h\"\n");
    let tf = |m| Some(Timeframe::Minutes { n: m });
    let errs = |c: Compiled| -> Vec<String> {
        c.diagnostics
            .0
            .into_iter()
            .filter(|d| d.is_error())
            .map(|d| d.code)
            .collect()
    };
    assert!(errs(compiled(&text, tf(5))).is_empty());
    assert_eq!(errs(compiled(&text, tf(30))), ["timeframe_below_chart"]);
    assert_eq!(errs(compiled(&text, tf(10))), ["timeframe_not_multiple"]);
    // Weeks straddle months, so a month built from weekly bars would be off by days
    let month = format!("{HEAD}series m = chart every 1mo\nplot m.close \"m\"\n");
    let week = Some(Timeframe::Weeks { n: 1 });
    assert_eq!(errs(compiled(&month, week)), ["timeframe_not_multiple"]);
    assert!(errs(compiled(&month, Some(Timeframe::DAY))).is_empty());
}

#[test]
fn counted_loops_bound_their_history_reads() {
    let p = program(
        "input n = 10 min 1 max 50\nvar total = 0\non bar chart\n  set total = 0\n  for i in 0 to n - 1\n    set total = total + chart.close[i]\n  end\nend\nplot total / n \"avg\"\n",
    );
    let body = &p.rules[0].body;
    assert!(
        body.iter()
            .any(|s| matches!(s, St::Count { from: 0, to: 9, .. }))
    );
    let found = format!("{body:?}");
    assert!(found.contains("FieldAt"), "{found}");
    let _ = Ex::Loop(0);
}

#[test]
fn indicator_and_strategy_items_stay_in_their_form() {
    let cases: &[(&str, &str)] = &[
        (
            "not_in_indicator",
            "capital 100000\nplot chart.close \"c\"\n",
        ),
        (
            "not_in_indicator",
            "instrument s = \"A.X\"\nplot chart.close \"c\"\n",
        ),
        (
            "not_in_indicator",
            "on start\n  notify \"x\"\nend\nplot chart.close \"c\"\n",
        ),
        (
            "not_in_indicator",
            "on bar chart\n  buy chart 1 lots\nend\nplot chart.close \"c\"\n",
        ),
        ("not_in_indicator", "plot ltp(chart) \"c\"\n"),
        (
            "not_a_source",
            "series s = nope every 5m\nplot chart.close \"c\"\n",
        ),
        (
            "duplicate_title",
            "plot chart.close \"c\"\nplot chart.open \"c\"\n",
        ),
        (
            "unknown_plot",
            "plot chart.close \"c\"\nfill \"c\", \"d\"\n",
        ),
        (
            "duplicate_setting",
            "overlay\npane\nplot chart.close \"c\"\n",
        ),
        ("out_of_range", "plot chart.close \"c\" width 9\n"),
        ("out_of_range", "background chart.close > 1 opacity 150%\n"),
        ("type_mismatch", "plot chart.close \"c\" color \"pink\"\n"),
        ("no_plots", "let a = 1\n"),
        (
            "loop_bound_unknown",
            "var t = 0\non bar chart\n  for i in 0 to chart.close\n    set t = i\n  end\nend\nplot t \"t\"\n",
        ),
        (
            "loop_too_long",
            "var t = 0\non bar chart\n  for i in 0 to 5000\n    set t = i\n  end\nend\nplot t \"t\"\n",
        ),
        ("unknown_option", "plot chart.close \"c\" style wavy\n"),
        (
            "duplicate_option",
            "plot chart.close \"c\" width 1 width 2\n",
        ),
    ];
    for (code, text) in cases {
        let found = codes(text);
        assert!(
            found.contains(&(*code).to_owned()),
            "{code}: {found:?}\n{text}"
        );
    }
}

#[test]
fn strategies_cannot_draw() {
    let text = "strategy \"s\"\ninstrument a = \"A.X\"\nseries b = a every 5m\nplot b.close \"c\"\non bar b\n  notify \"x\"\nend\n";
    let found: Vec<String> = check_text(text, &InputValues::new(), &Limits::default())
        .1
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert!(found.contains(&"not_in_strategy".to_owned()), "{found:?}");
}

#[test]
fn indicators_print_back_to_the_same_text() {
    let text = "indicator \"Bands\"\noverlay\n\ninput n = 20 min 2\ninput up = #26a65b\n\nlet mid = sma(chart.close, n)\nlet dev = stdev(chart.close, n)\n\nplot mid \"Mid\" color up width 2\nplot mid + 2 * dev \"Upper\" style step\nplot mid - 2 * dev \"Lower\"\nfill \"Upper\", \"Lower\" opacity 10%\nmarker chart.close > mid + 2 * dev \"Hi\" shape circle at above\nbackground chart.close < mid - 2 * dev color #e0464c opacity 5%\n";
    let parsed = crate::parser::parse(text);
    assert!(parsed.diagnostics.0.is_empty(), "{:?}", parsed.diagnostics);
    let printed = crate::printer::print(&parsed.tree.unwrap());
    assert_eq!(printed, text);
    let again = crate::printer::print(&crate::parser::parse(&printed).tree.unwrap());
    assert_eq!(printed, again);
    let c = compiled(&printed, None);
    assert!(
        c.diagnostics.0.iter().all(|d| !d.is_error()),
        "{:?}\n{printed}",
        c.diagnostics
    );
}

#[test]
fn session_functions_work_on_the_shortest_bars_and_lengths_stay_limited() {
    let shortest = Some(Timeframe::Millis { n: 1 });
    let vwap = format!("{HEAD}plot sma(vwap(chart), 20) \"v\"\n");
    let c = compiled(&vwap, shortest);
    assert!(
        !c.diagnostics.0.iter().any(|d| d.is_error()),
        "{:?}",
        c.diagnostics
    );
    let long = format!("{HEAD}plot ema(chart.close, 3000) \"e\"\n");
    let c = compiled(&long, shortest);
    assert!(c.diagnostics.0.iter().any(|d| d.code == "warmup_too_long"));
}
