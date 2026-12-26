use super::*;
use crate::Compiled;

const BASE: &str = "strategy \"t\"\ncapital 100000\ninstrument stock = \"ACME.X\"\nseries bars = stock every 5m\nschedule\n  square_off 15:15\nend\n";

const RSI_BANDS: &str = "indicator \"RSI bands\"\npane\ninput length = 14 min 2 max 100\nlet r = rsi(chart.close, length)\nvar ups = 0\non bar chart\n  if chart.close > chart.close[1] then\n    set ups = ups + 1\n  end\nend\nplot r \"RSI\"\nplot ups \"Ups\"\nhline 70 \"Top\"\nmarker crosses_above(r, 30) \"Buy\"\nbackground r > 70 color red\n";

fn used(text: &str) -> Vec<UsedIndicator> {
    vec![UsedIndicator {
        name: "RSI bands".into(),
        version: 3,
        text: text.into(),
    }]
}

fn check(body: &str, used: &[UsedIndicator]) -> Compiled {
    let text = format!("{BASE}use indicator \"RSI bands\" version 3 as rb\n{body}");
    check_text_with(&text, &InputValues::new(), &Limits::default(), used).1
}

fn codes(c: &Compiled) -> Vec<String> {
    c.diagnostics.0.iter().map(|d| d.code.clone()).collect()
}

fn ok(c: &Compiled) -> &crate::ir::Program {
    let errors: Vec<_> = c.diagnostics.0.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    c.program.as_ref().unwrap()
}

#[test]
fn a_used_plot_compiles_to_the_indicators_nodes() {
    let c = check(
        "on bar bars\n  when rb(bars).plot(\"RSI\") < 30\n  notify \"low\"\nend\n",
        &used(RSI_BANDS),
    );
    let p = ok(&c);
    let alone = crate::compile::check_text(RSI_BANDS, &InputValues::new(), &Limits::default())
        .1
        .program
        .unwrap();
    let kinds = |p: &crate::ir::Program| -> Vec<String> {
        p.nodes.iter().map(|n| format!("{:?}", n.kind)).collect()
    };
    let all = kinds(&alone);
    assert!(!kinds(p).is_empty());
    assert!(
        kinds(p).iter().all(|k| all.contains(k)),
        "{:?} {all:?}",
        kinds(p)
    );
    // Only the RSI is read, so the var and its rule are left out
    assert!(p.vars.is_empty());
    assert_eq!(p.rules.len(), 1);
    assert!(c.diagnostics.0.iter().all(|d| d.code != "unused_name"));
}

#[test]
fn a_plot_kept_by_a_rule_copies_the_var_and_rule_before_the_strategys() {
    let c = check(
        "on bar bars\n  when rb(bars).plot(\"Ups\") > 3 and rb(bars).marker(\"Buy\")\n  notify \"x\"\nend\n",
        &used(RSI_BANDS),
    );
    let p = ok(&c);
    assert_eq!(p.vars.len(), 1);
    assert_eq!(p.vars[0].name, "rb__ups");
    assert_eq!(p.rules.len(), 2);
}

#[test]
fn input_overrides_make_separate_copies() {
    let c = check(
        "on bar bars\n  when rb(bars, length: 7).plot(\"Ups\") > rb(bars).plot(\"Ups\")\n  notify \"x\"\nend\n",
        &used(RSI_BANDS),
    );
    let p = ok(&c);
    assert_eq!(p.vars.len(), 2);
    let names: Vec<&str> = p.vars.iter().map(|v| v.name.as_str()).collect();
    assert!(
        names.contains(&"rb__ups") && names.contains(&"rb2__ups"),
        "{names:?}"
    );
}

#[test]
fn hlines_read_as_plots() {
    let c = check(
        "on bar bars\n  when rb(bars).plot(\"RSI\") > rb(bars).plot(\"Top\")\n  notify \"x\"\nend\n",
        &used(RSI_BANDS),
    );
    ok(&c);
}

#[test]
fn findings_name_what_is_wrong() {
    let rule = |e: &str| format!("on bar bars\n  when {e}\n  notify \"x\"\nend\n");
    let cases = [
        ("rb(bars).plot(\"Nope\") > 1", "unknown_plot"),
        ("rb(bars).marker(\"RSI\")", "unknown_plot"),
        ("rb(bars, size: 3).plot(\"RSI\") > 1", "unknown_argument"),
        ("rb(bars, length: 500).plot(\"RSI\") > 1", "out_of_range"),
        ("rb(stock).plot(\"RSI\") > 1", "needs_series"),
        ("rb(bars).value(\"RSI\") > 1", "unknown_method"),
        ("rb(bars) > 1", "needs_plot"),
    ];
    for (e, code) in cases {
        let c = check(&rule(e), &used(RSI_BANDS));
        assert!(codes(&c).iter().any(|c| c == code), "{e}: {:?}", codes(&c));
        assert!(c.program.is_none());
    }
}

#[test]
fn a_missing_or_broken_indicator_is_reported_at_its_use_line() {
    let body = "on bar bars\n  when rb(bars).plot(\"RSI\") > 1\n  notify \"x\"\nend\n";
    let missing = check(body, &[]);
    assert_eq!(
        codes(&missing)
            .iter()
            .filter(|c| *c == "unknown_indicator")
            .count(),
        1
    );
    let d = missing
        .diagnostics
        .0
        .iter()
        .find(|d| d.code == "unknown_indicator")
        .unwrap();
    assert_eq!(d.path, "items[4]");
    let broken = check(body, &used("indicator \"x\"\nplot nope \"RSI\"\n"));
    assert_eq!(codes(&broken), vec!["indicator_has_errors".to_owned()]);
    let strategy = check(body, &used(BASE));
    assert!(codes(&strategy).contains(&"indicator_has_errors".to_owned()));
}

#[test]
fn findings_in_the_strategy_keep_their_paths() {
    let c = check(
        "let unused = 1\non bar bars\n  when rb(bars).plot(\"Ups\") > 1\n  notify \"x\"\nend\n",
        &used(RSI_BANDS),
    );
    let d = c
        .diagnostics
        .0
        .iter()
        .find(|d| d.code == "unused_name")
        .unwrap();
    assert_eq!(d.path, "items[5]");
}

#[test]
fn a_strategy_without_uses_compiles_as_before() {
    let text = format!("{BASE}on bar bars\n  when bars.close > 1\n  notify \"x\"\nend\n");
    let with = check_text_with(&text, &InputValues::new(), &Limits::default(), &[]).1;
    let plain = crate::compile::check_text(&text, &InputValues::new(), &Limits::default()).1;
    assert_eq!(with.diagnostics, plain.diagnostics);
    assert_eq!(with.program.is_some(), plain.program.is_some());
}

#[test]
fn used_indicators_lists_names_and_versions() {
    let tree = parse(&format!("{BASE}use indicator \"A\" version 2 as a\n"))
        .tree
        .unwrap();
    assert_eq!(used_indicators(&tree), vec![("A".to_owned(), 2)]);
}

#[test]
fn a_universe_series_keeps_the_indicators_vars_per_member() {
    let text = format!(
        "{BASE}universe u = \"S0.X\", \"S1.X\"\nseries ub = u every 5m\nuse indicator \"RSI bands\" version 3 as rb\non bar ub\n  when rb(ub).plot(\"Ups\") > 3 and rb(ub).plot(\"RSI\") < 30\n  notify \"x\"\nend\n"
    );
    let c = check_text_with(
        &text,
        &InputValues::new(),
        &Limits::default(),
        &used(RSI_BANDS),
    )
    .1;
    let p = ok(&c);
    assert_eq!(p.vars.len(), 1);
    assert_eq!(p.vars[0].name, "rb__ups");
    assert!(p.vars[0].per.is_some(), "one count per member");
    assert_eq!(p.rules.len(), 2);
    assert!(p.rules.iter().all(|r| r.member_universe.is_some()));
}
