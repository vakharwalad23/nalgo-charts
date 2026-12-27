use super::*;
use crate::ir::{Ex, NodeKind, St};

const BASE: &str = "strategy \"t\"\ncapital 100000\ninstrument stock = \"ACME.X\"\nseries bars = stock every 5m\nschedule\n  square_off 15:15\nend\n";

const TEMPLATES: [&str; 3] = [
    include_str!("../samples/crossover.nsl"),
    include_str!("../samples/pair.nsl"),
    include_str!("../samples/rotation.nsl"),
];

fn check_with(text: &str, inputs: &InputValues, limits: &Limits) -> Compiled {
    check_text(text, inputs, limits).1
}

fn check(text: &str) -> Compiled {
    check_with(text, &InputValues::new(), &Limits::default())
}

fn codes(text: &str) -> Vec<String> {
    check(text)
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect()
}

fn program(text: &str) -> Program {
    let compiled = check(text);
    let errors: Vec<_> = compiled
        .diagnostics
        .0
        .iter()
        .filter(|d| d.is_error())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    compiled.program.unwrap()
}

#[test]
fn templates_compile_without_errors_or_warnings() {
    for text in TEMPLATES {
        let compiled = check(text);
        assert!(
            compiled.diagnostics.0.is_empty(),
            "{:#?}",
            compiled.diagnostics
        );
        assert!(compiled.program.is_some());
        assert!(compiled.requirements.is_some());
    }
}

#[test]
fn ema_template_warms_up_and_shares_nodes() {
    let p = program(TEMPLATES[0]);
    assert_eq!(p.series.len(), 1);
    // ema(close, 21) settles after 3 * 21 bars, and a crossing of it needs one bar more
    assert_eq!(p.series[0].warmup, 64);
    let emas = p
        .nodes
        .iter()
        .filter(|n| {
            matches!(
                n.kind,
                NodeKind::Func {
                    func: crate::catalog::Func::Ema,
                    ..
                }
            )
        })
        .count();
    assert_eq!(emas, 2);
    let req = Requirements::of(&p);
    assert_eq!(req.instruments, vec!["ACME.X".to_owned()]);
    assert_eq!(req.series[0].timeframe, "5m");
}

#[test]
fn rotation_template_binds_members() {
    let p = program(TEMPLATES[2]);
    assert_eq!(p.legs.len(), 1);
    assert_eq!(p.legs[0].per, Some(0));
    assert_eq!(p.loop_slots, 2);
    assert!(p.nodes.iter().all(|n| n.universe == Some(0)));
    assert!(matches!(p.rules[0].body[0], St::For { .. }));
}

#[test]
fn straddle_template_resolves_legs_and_risk() {
    let p = program(TEMPLATES[1]);
    let names: Vec<_> = p.legs.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["call_leg", "put_leg"]);
    assert_eq!(p.groups.len(), 1);
    assert_eq!(p.risk.lock_profit, Some((2000.0, 3000.0)));
    let req = Requirements::of(&p);
    assert_eq!(req.selectors, ["upper", "lower"]);
}

#[test]
fn constants_fold_and_duplicate_nodes_are_shared() {
    let p = program(&format!(
        "{BASE}let a = ema(bars.close, 2 * 5)\nlet b = ema(bars.close, 10)\non bar bars\n  when a > b + (1 + 1)\n  notify \"x\"\nend\n"
    ));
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
    let p = program(&format!(
        "{BASE}on bar bars\n  when bars.close[3] > ema(bars.close, 5)[2]\n  notify \"x\"\nend\n"
    ));
    assert_eq!(p.series[0].keep, 4);
    assert!(p.nodes.iter().any(|n| n.kind == NodeKind::History(2)));
}

#[test]
fn inputs_take_overrides_within_bounds() {
    let text = format!(
        "{BASE}input stop_pct = 30% min 5% max 50%\ninput n = 9 min 2 max 100\non bar bars\n  when ema(bars.close, n) > 0\n  buy stock 1 lots stop_loss stop_pct\nend\n"
    );
    let mut inputs = InputValues::new();
    inputs.insert("stop_pct".into(), serde_json::json!(40));
    inputs.insert("n".into(), serde_json::json!("12"));
    let compiled = check_with(&text, &inputs, &Limits::default());
    let p = compiled
        .program
        .unwrap_or_else(|| panic!("{:#?}", compiled.diagnostics));
    assert_eq!(p.inputs[0].value, serde_json::json!(40.0));
    assert_eq!(p.inputs[1].value, serde_json::json!(12.0));
    inputs.insert("stop_pct".into(), serde_json::json!(60));
    inputs.insert("nope".into(), serde_json::json!(1));
    let found: Vec<_> = check_with(&text, &inputs, &Limits::default())
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert!(
        found.contains(&"input_out_of_range".to_owned()),
        "{found:?}"
    );
    assert!(found.contains(&"unknown_input".to_owned()), "{found:?}");
    let mut wrong = InputValues::new();
    wrong.insert("n".into(), serde_json::json!(true));
    let found: Vec<_> = check_with(&text, &wrong, &Limits::default())
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert!(found.contains(&"input_type".to_owned()), "{found:?}");
}

#[test]
fn limits_are_enforced() {
    let limits = Limits {
        rules: 0,
        source_bytes: 10_000,
        tree_nodes: 3,
        ..Limits::default()
    };
    let text = format!("{BASE}on start\n  notify \"x\"\nend\n");
    let found: Vec<_> = check_with(&text, &InputValues::new(), &limits)
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert!(found.contains(&"too_many".to_owned()));
    assert!(found.contains(&"too_large".to_owned()));
    let limits = Limits {
        source_bytes: 10,
        ..Limits::default()
    };
    let found: Vec<_> = check_with(&text, &InputValues::new(), &limits)
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(found, ["too_long"]);
}

#[test]
fn trees_without_text_are_checked_too() {
    let mut tree = crate::parse(&format!(
        "{BASE}on start\n  buy stock 1 lots as a group g\n    stop_loss 5 points\nend\n"
    ))
    .tree
    .unwrap();
    let crate::tree::Item::Rule(rule) = tree.items.last_mut().unwrap() else {
        panic!()
    };
    let crate::tree::Stmt::Order(order) = &mut rule.body[0] else {
        panic!()
    };
    order.leg = Some("Bad".into());
    order.group = None;
    order.all_or_none = true;
    if let Some(spec) = order.stop_loss.as_mut() {
        spec.follow = true;
    }
    let json = serde_json::to_string(&tree).unwrap();
    let tree: crate::Script = serde_json::from_str(&json).unwrap();
    let found: Vec<_> = compile(&tree, &InputValues::new(), &Limits::default())
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect();
    for code in ["invalid_name", "all_or_none_needs_group", "follow_needs_at"] {
        assert!(found.contains(&code.to_owned()), "{code}: {found:?}");
    }
}

#[test]
fn deep_let_chains_stop_at_the_budget() {
    let mut text = format!("{BASE}let a0 = bars.close\n");
    for i in 1..25 {
        text.push_str(&format!("let a{i} = a{} + a{}\n", i - 1, i - 1));
    }
    text.push_str("on bar bars\n  when a24 > 0\n  notify \"x\"\nend\n");
    assert!(codes(&text).contains(&"too_complex".to_owned()));
}

#[test]
fn every_diagnostic_code_has_a_case() {
    let universe = "universe u = \"A.X\", \"B.X\"\nseries d = u every 1d\n";
    let cases: &[(&str, String)] = &[
        ("input_bound", "input n = 5 min 10 max 1\n".into()),
        ("input_not_a_choice", "input mode = \"a\" choices \"b\", \"c\"\n".into()),
        ("input_out_of_range", "input n = 50 min 1 max 10\n".into()),
        ("not_constant", "input n = ltp(stock)\n".into()),
        ("shadows_builtin", "define ema(x) = x\n".into()),
        ("duplicate_name", "let a = 1\nlet a = 2\n".into()),
        ("duplicate_setting", "capital 200000\n".into()),
        ("duplicate_block", "schedule\n  days mon\nend\n".into()),
        ("invalid_key", "instrument bad = \"A B\"\n".into()),
        ("future_weekly", "future f = stock expiry weekly 0\n".into()),
        ("not_an_underlying", "future f = bars expiry monthly 0\n".into()),
        ("invalid_date", "let a = 2026-02-30\n".into()),
        ("out_of_range", "let a = bars.close[6000]\n".into()),
        ("percent_vs_number", "let a = 2% + 1\n".into()),
        ("type_mismatch", "let a = true + 1\n".into()),
        ("duplicate_member", "universe w = \"A.X\", \"A.X\"\n".into()),
        ("not_a_source", "series s2 = bars every 1m\n".into()),
        ("not_a_universe", "var v = 0 per stock\n".into()),
        ("var_needs_type", "var v = na\n".into()),
        ("unknown_name", "let a = nope\n".into()),
        ("needs_field", "let a = bars + 1\n".into()),
        ("not_a_value", "define f(x) = x\nlet a = f + 1\n".into()),
        ("var_needs_member", format!("{universe}var v = 0 per u\non bar bars\n  set v = 1\nend\n")),
        ("cyclic_definition", "let a = b\nlet b = a\n".into()),
        ("unknown_field", "let a = bars.foo\n".into()),
        ("universe_outside_loop", format!("{universe}on bar bars\n  when d.close > 1\n  notify \"x\"\nend\n")),
        ("needs_series", "let a = ema(ltp(stock), 5)\n".into()),
        ("not_a_function", "let a = 1\nlet b = a(1)\n".into()),
        ("unknown_function", "let a = emaa(bars.close, 5)\n".into()),
        ("unknown_argument", "let a = rsi(bars.close, m: 5)\n".into()),
        ("missing_argument", "let a = sma(bars.close)\n".into()),
        ("too_many_arguments", "let a = sma(bars.close, 5, 6)\n".into()),
        ("duplicate_argument", "let a = rsi(bars.close, 5, n: 6)\n".into()),
        ("unknown_choice", "let a = pivots(bars, \"x\").p\n".into()),
        ("needs_series_name", "let a = atr(bars.close)\n".into()),
        ("expects_leg", "let a = qty(stock)\n".into()),
        ("unknown_leg", "let a = qty(nope)\n".into()),
        ("not_per_member", "on start\n  when qty(l[stock]) > 0\n  buy stock 1 lots as l\nend\n".into()),
        ("leg_needs_member", format!("{universe}on bar bars\n  for s in u\n    buy s 1 lots as p\n  end\n  if qty(p) > 0 then\n    notify \"x\"\n  end\nend\n")),
        ("needs_intraday_series", "series w = stock every 1w\nlet a = vwap(w)\n".into()),
        ("mixed_universes", format!("{universe}universe v = \"C.X\"\nseries e = v every 1d\non bar bars\n  for a in u\n    for b in v\n      if ema(d.close + e.close, 5) > 0 then\n        notify \"x\"\n      end\n    end\n  end\nend\n")),
        ("warmup_too_long", "let a = ema(bars.close, 3000)\n".into()),
        ("uneven_clocks", "series b7 = stock every 7m\nlet a = sma(bars.close - b7.close, 5)\n".into()),
        ("member_outside_event", "let a = member()\n".into()),
        ("wrong_argument_count", "define f(x) = x\nlet a = f(1, 2)\n".into()),
        ("recursive_define", "define f(x) = f(x)\nlet a = f(1)\n".into()),
        ("leg_scope_conflict", format!("{universe}on bar bars\n  for s in u\n    buy s 1 lots as p\n  end\n  buy stock 1 lots as p\nend\n")),
        ("group_scope_conflict", format!("{universe}on bar bars\n  for s in u\n    buy s 1 lots as p group g\n  end\n  buy stock 1 lots as q group g\nend\n")),
        ("not_a_selector", "on start\n  resolve stock\nend\n".into()),
        ("not_a_var", "on start\n  set stock = 1\nend\n".into()),
        ("notify_placeholder", "on start\n  notify \"x {1 +}\"\nend\n".into()),
        ("not_a_set", "on start\n  for s in 5\n    notify \"x\"\n  end\nend\n".into()),
        ("after_same_leg", "on start\n  buy stock 1 lots as a after a filled\nend\n".into()),
        ("invalid_duration", "on start\n  buy stock 1 lots limit 10 as a cancel_after 0m\nend\n".into()),
        ("cancel_after_market", "on start\n  buy stock 1 lots as a cancel_after 1m\nend\n".into()),
        ("targets_over_100", "on start\n  buy stock 1 lots as a target 10 points qty 60% target 20 points qty 50%\nend\n".into()),
        ("targets_over_100", "on start\n  buy stock 1 lots as a target 10 points qty 100% target 20 points\nend\n".into()),
        ("target_rest_not_last", "on start\n  buy stock 1 lots as a target 10 points target 20 points qty 50%\nend\n".into()),
        ("unknown_series", "on bar nope\n  notify \"x\"\nend\n".into()),
        ("invalid_tag", format!("on start\n  buy stock 1 lots tag \"{}\"\nend\n", "x".repeat(70))),
        ("risk_size_needs_stop", "on start\n  buy stock risk 1000\nend\n".into()),
        ("risk_size_needs_price_stop", "on start\n  buy stock risk 1000 stop_loss 500 money\nend\n".into()),
        ("size_not_positive", "on start\n  buy stock 0 lots\nend\n".into()),
        ("lots_not_whole", "on start\n  buy stock 1.5 lots\nend\n".into()),
        ("price_not_positive", "on start\n  buy stock 1 lots limit 0\nend\n".into()),
        ("spec_needs_unit", "on start\n  buy stock 1 lots stop_loss 5\nend\n".into()),
        ("group_spec_kind", "on start\n  buy stock 1 lots group g\n  protect g stop_loss 10 points\nend\n".into()),
        ("spec_not_positive", "on start\n  buy stock 1 lots stop_loss 0 points\nend\n".into()),
        ("not_an_instrument", "on tick bars\n  notify \"x\"\nend\n".into()),
        ("time_not_fixed", "on time now()\n  notify \"x\"\nend\n".into()),
        ("duplicate_day", "risk\n  max_trades_day 2\nend\nschedule\n  days mon, mon\nend\n".into()),
        ("empty_window", "on start\n  notify \"x\"\nend\n".into()),
        ("lock_above_trigger", "risk\n  lock_profit 5000 after 1000\nend\n".into()),
        ("trail_profit_needs_lock", "risk\n  trail_profit 100 per 1000\nend\n".into()),
        ("unused_name", "let a = 1\n".into()),
        ("no_rules", String::new()),
    ];
    for (code, extra) in cases {
        let text = if *code == "empty_window" {
            BASE.replace("  square_off 15:15", "  entries 10:00 to 09:00") + extra
        } else {
            format!("{BASE}{extra}")
        };
        let found = codes(&text);
        assert!(
            found.contains(&(*code).to_owned()),
            "{code}: {found:?}\n{text}"
        );
    }
}

#[test]
fn whole_strategy_warnings() {
    let no_schedule =
        "strategy \"t\"\ninstrument stock = \"ACME.X\"\non start\n  buy stock capital 10%\nend\n";
    let found = codes(no_schedule);
    assert!(found.contains(&"no_square_off".to_owned()), "{found:?}");
    assert!(found.contains(&"needs_capital".to_owned()), "{found:?}");
    let late = BASE.replace(
        "  square_off 15:15",
        "  entries 09:20 to 15:30\n  square_off 15:15",
    );
    let found = codes(&format!("{late}on start\n  notify \"x\"\nend\n"));
    assert!(
        found.contains(&"entries_after_square_off".to_owned()),
        "{found:?}"
    );
}

#[test]
fn errors_carry_spans_and_paths() {
    let compiled = check(&format!(
        "{BASE}on start\n  buy stock 1 lots stop_loss 5\nend\n"
    ));
    let d = compiled
        .diagnostics
        .0
        .iter()
        .find(|d| d.code == "spec_needs_unit")
        .unwrap();
    assert_eq!(d.path, "items[4].body[0].stop_loss");
    let span = d.span.unwrap();
    assert_eq!((span.line, span.column), (9, 30));
}

#[test]
fn suggestions_name_close_matches() {
    let compiled = check(&format!("{BASE}let fast = 1\nlet a = fsat + 1\n"));
    let d = compiled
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

#[test]
fn lexer_parser_and_setting_codes_have_a_case() {
    let rule = "on start\n  notify \"x\"\nend\n";
    let cases: [(&str, String); 5] = [
        (
            "capital_not_positive",
            BASE.replace("capital 100000", "capital 0") + rule,
        ),
        (
            "invalid_escape",
            format!("{BASE}on start\n  notify \"a \\q\"\nend\n"),
        ),
        (
            "unknown_exit_reason",
            format!("{BASE}on exit a reason nope\n  notify \"x\"\nend\n"),
        ),
        ("unknown_product", format!("{BASE}product nope\n{rule}")),
        ("unknown_type", format!("{BASE}var v: nope = 0\n{rule}")),
    ];
    for (code, text) in cases {
        let found = codes(&text);
        assert!(
            found.contains(&code.to_owned()),
            "{code}: {found:?}\n{text}"
        );
    }
}
