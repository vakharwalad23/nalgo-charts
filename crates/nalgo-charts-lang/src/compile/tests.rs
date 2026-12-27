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
    #[cfg(feature = "strategy")]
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
#[cfg(feature = "strategy")]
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
#[cfg(feature = "strategy")]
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

#[test]
fn constants_fold_and_duplicate_nodes_are_shared() {
    let p = program(
        "let a = ema(chart.close, 2 * 5)\nlet b = ema(chart.close, 10)\nvar v = 0\non bar chart when a > b + (1 + 1)\n  set v = 1\nend\nplot v \"v\"\n",
    );
    assert_eq!(p.nodes.len(), 1);
    let Some(Ex::Binary(_, _, right)) = &p.rules[0].guard else {
        panic!()
    };
    assert!(
        matches!(right.as_ref(), Ex::Binary(_, _, c) if **c == Ex::Const(crate::ir::Value::Num(2.0)))
    );
}

#[test]
fn history_reads_series_directly_or_through_a_node() {
    let p = program("plot chart.close[3] - ema(chart.close, 5)[2] \"d\"\n");
    assert_eq!(p.series[0].keep, 4);
    assert!(
        p.nodes
            .iter()
            .any(|n| n.kind == crate::ir::NodeKind::History(2))
    );
}

#[test]
fn inputs_take_overrides_within_bounds() {
    let text = format!(
        "{HEAD}input pct = 30% min 5% max 50%\ninput n = 9 min 2 max 100\nplot ema(chart.close, n) * pct \"e\"\n"
    );
    let run = |values: serde_json::Value| {
        let serde_json::Value::Object(inputs) = values else {
            panic!()
        };
        check_text(&text, &inputs, &Limits::default()).1
    };
    let p = run(serde_json::json!({"pct": 40, "n": "12"}))
        .program
        .unwrap();
    assert_eq!(p.inputs[0].value, serde_json::json!(40.0));
    assert_eq!(p.inputs[1].value, serde_json::json!(12.0));
    for (values, code) in [
        (serde_json::json!({"pct": 60}), "input_out_of_range"),
        (serde_json::json!({"nope": 1}), "unknown_input"),
        (serde_json::json!({"n": true}), "input_type"),
    ] {
        let found = run(values).diagnostics;
        assert!(found.0.iter().any(|d| d.code == code), "{code}: {found:?}");
    }
}

#[test]
fn limits_are_enforced() {
    let text = format!("{HEAD}var v = 0\non bar chart\n  set v = 1\nend\nplot v \"v\"\n");
    let found = |limits: &Limits| -> Vec<String> {
        let c = check_text(&text, &InputValues::new(), limits).1;
        c.diagnostics.0.into_iter().map(|d| d.code).collect()
    };
    let small = Limits {
        rules: 0,
        tree_nodes: 3,
        ..Limits::default()
    };
    let codes = found(&small);
    assert!(codes.contains(&"too_many".to_owned()), "{codes:?}");
    assert!(codes.contains(&"too_large".to_owned()), "{codes:?}");
    let short = Limits {
        source_bytes: 10,
        ..Limits::default()
    };
    assert_eq!(found(&short), ["too_long"]);
}

#[test]
fn trees_without_text_are_checked_too() {
    let mut tree = crate::parse(&format!(
        "{HEAD}let good = 1\nplot good \"g\" color #112233\n"
    ))
    .tree
    .unwrap();
    let crate::tree::Item::Let { name, .. } = &mut tree.items[0] else {
        panic!()
    };
    *name = "Bad".into();
    let json = serde_json::to_string(&tree)
        .unwrap()
        .replace("#112233", "#nope");
    let tree: crate::Script = serde_json::from_str(&json).unwrap();
    let found = compile(&tree, &InputValues::new(), &Limits::default()).diagnostics;
    for code in ["invalid_name", "invalid_color"] {
        assert!(found.0.iter().any(|d| d.code == code), "{code}: {found:?}");
    }
}

#[test]
fn errors_carry_spans_and_paths() {
    let c = compiled(&format!("{HEAD}let a = 1\nplot a + 2% \"x\"\n"), None);
    let d = c
        .diagnostics
        .0
        .iter()
        .find(|d| d.code == "percent_vs_number")
        .unwrap();
    assert!(d.path.starts_with("items[1]"), "{}", d.path);
    let span = d.span.unwrap();
    assert_eq!((span.line, span.column), (3, 6));
}

#[test]
fn suggestions_name_close_matches() {
    let c = compiled(&format!("{HEAD}let fast = 1\nlet a = fsat + 1\n"), None);
    let d = c
        .diagnostics
        .0
        .iter()
        .find(|d| d.code == "unknown_name")
        .unwrap();
    assert!(d.message.contains("`fast`"), "{}", d.message);
    assert_eq!(
        super::suggest("ema", ["sma", "rsi"].into_iter()),
        Some("sma".to_owned())
    );
    assert_eq!(super::suggest("abcdef", ["xyz"].into_iter()), None);
}

// One text per code an indicator can give; the last test below holds the list to the table
fn cases() -> Vec<(&'static str, String)> {
    let chain: String = (1..25)
        .map(|i| format!("let a{i} = a{} + a{}\n", i - 1, i - 1))
        .collect();
    let count = |to: &str| {
        format!(
            "var t = 0\non bar chart\n  for i in 0 to {to}\n    set t = i\n  end\nend\nplot t \"t\"\n"
        )
    };
    [
        ("chained_comparison", "let x = 1 < 2 < 3\n"),
        ("cyclic_definition", "let a = b\nlet b = a\n"),
        ("duplicate_argument", "let a = rsi(chart.close, 5, n: 6)\n"),
        ("duplicate_first_line", "indicator \"two\"\n"),
        ("duplicate_name", "let a = 1\nlet a = 2\n"),
        ("duplicate_option", "plot chart.close \"c\" width 1 width 2\n"),
        ("duplicate_setting", "overlay\npane\n"),
        ("duplicate_title", "plot chart.close \"c\"\nplot chart.open \"c\"\n"),
        ("input_bound", "input n = 5 min 10 max 1\n"),
        ("input_not_a_choice", "input mode = \"a\" choices \"b\", \"c\"\n"),
        ("input_out_of_range", "input n = 50 min 1 max 10\n"),
        ("invalid_date", "let a = 2026-02-30\n"),
        ("invalid_duration", "let a = 1.5m\n"),
        ("invalid_escape", "description \"a \\q\"\n"),
        ("invalid_name", "let Bad = 1\n"),
        ("invalid_number", "let a = 5mx\n"),
        ("invalid_time", "let a = 25:00\n"),
        ("invalid_timeframe", "series s = chart every 0h\n"),
        ("missing_argument", "let a = sma(chart.close)\n"),
        ("needs_field", "let a = chart + 1\n"),
        ("needs_intraday_series", "series w = chart every 1w\nlet a = vwap(w)\n"),
        ("needs_series", "let a = ema(5, 5)\n"),
        ("needs_series_name", "let a = atr(chart.close)\n"),
        ("no_plots", "let a = 1\n"),
        ("not_a_function", "let a = 1\nlet b = a(1)\n"),
        ("not_a_source", "series s = nope every 5m\n"),
        ("not_a_value", "define f(x) = x\nlet a = f + 1\n"),
        ("not_a_var", "let a = 1\non bar chart\n  set a = 2\nend\n"),
        ("not_constant", "input n = chart.close\n"),
        ("out_of_range", "let a = chart.close[6000]\n"),
        ("percent_vs_number", "let a = 2% + 1\n"),
        ("positional_after_named", "let a = rsi(n: 5, chart.close)\n"),
        ("recursive_define", "define f(x) = f(x)\nlet a = f(1)\n"),
        ("reserved_word", "let end = 1\n"),
        ("shadows_builtin", "define ema(x) = x\n"),
        ("timeframe_not_multiple", "series s = chart every 90s\n"),
        ("too_deep", ""),
        ("too_many_arguments", "let a = sma(chart.close, 5, 6)\n"),
        ("type_mismatch", "let a = true + 1\n"),
        ("unclosed_block", "on bar chart\non bar chart\nend\n"),
        ("unclosed_string", "description \"a\n"),
        ("uneven_clocks", "series a = chart every 2m\nseries b = chart every 3m\nlet x = sma(a.close - b.close, 5)\n"),
        ("unexpected_character", "let a = 1 ` 2\n"),
        ("unexpected_token", "jump\n"),
        ("unknown_argument", "let a = rsi(chart.close, m: 5)\n"),
        ("unknown_choice", "let a = pivots(chart, \"x\").p\n"),
        ("unknown_event", "on soon\nend\n"),
        ("unknown_field", "let a = chart.foo\n"),
        ("unknown_function", "let a = emaa(chart.close, 5)\n"),
        ("unknown_name", "let a = nope\n"),
        ("unknown_option", "plot chart.close \"c\" style wavy\n"),
        ("unknown_plot", "plot chart.close \"c\"\nfill \"c\", \"d\"\n"),
        ("unknown_series", "on bar nope\nend\n"),
        ("unknown_statement", "on bar chart\n  jump\nend\n"),
        ("unknown_type", "var v: nope = 0\n"),
        ("unused_name", "let a = 1\n"),
        ("var_needs_type", "var v = na\n"),
        ("warmup_too_long", "let a = ema(chart.close, 3000)\n"),
        ("wrong_argument_count", "define f(x) = x\nlet a = f(1, 2)\n"),
    ]
    .into_iter()
    .map(|(code, text)| match code {
        "too_deep" => (code, format!("let x = {}1{}\n", "(".repeat(500), ")".repeat(500))),
        _ => (code, text.to_owned()),
    })
    .chain([
        ("loop_bound_unknown", count("chart.close")),
        ("loop_too_long", count("5000")),
        ("too_complex", format!("let a0 = chart.close\n{chain}plot a24 \"a\"\n")),
    ])
    .collect()
}

#[test]
fn every_code_an_indicator_can_give_has_a_case() {
    let cases = cases();
    for (code, text) in &cases {
        let found = codes(text);
        assert!(
            found.contains(&(*code).to_owned()),
            "{code}: {found:?}\n{text}"
        );
    }
    // These need input values, limits or a chart and have tests of their own
    let elsewhere = [
        "input_type",
        "invalid_color",
        "timeframe_below_chart",
        "too_large",
        "too_long",
        "too_many",
        "unknown_input",
    ];
    for d in crate::catalog::DIAGNOSTICS {
        assert!(
            elsewhere.contains(&d.code) || cases.iter().any(|(c, _)| *c == d.code),
            "{} has no case",
            d.code
        );
    }
}
