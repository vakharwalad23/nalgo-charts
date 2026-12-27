use super::{Translation, translate};
use nalgo_charts_lang::compile::{Context, InputValues, Limits, check_text_in};
use nalgo_charts_lang::tree::Timeframe;

pub(super) fn pine(body: &str) -> Translation {
    translate(&format!("//@version=5\nindicator(\"T\")\n{body}\n"))
}

// The translation of a script that loses nothing, checked with no errors on a 5 minute chart
pub(super) fn clean(body: &str) -> String {
    let t = pine(body);
    assert!(t.dropped.is_empty(), "{:#?}\n{}", t.dropped, t.text);
    let context = Context {
        chart_timeframe: Some(Timeframe::Minutes { n: 5 }),
    };
    let (_, c) = check_text_in(&t.text, &InputValues::new(), &Limits::default(), &context);
    let errors: Vec<_> = c.diagnostics.0.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:#?}\n{}", t.text);
    t.text
}

pub(super) fn has(text: &str, wanted: &[&str]) {
    for w in wanted {
        assert!(text.contains(w), "missing `{w}` in:\n{text}");
    }
}

// The dropped constructs, and the check that each left a comment
pub(super) fn dropped(body: &str) -> Vec<String> {
    let t = pine(body);
    for d in &t.dropped {
        assert!(
            t.text.contains(&format!("pine line {}", d.line)),
            "no comment for {d:?}:\n{}",
            t.text
        );
    }
    assert!(
        nalgo_charts_lang::parse(&t.text)
            .diagnostics
            .0
            .iter()
            .all(|d| !d.is_error()),
        "{}",
        t.text
    );
    t.dropped.into_iter().map(|d| d.what).collect()
}

#[test]
fn header_sets_title_and_placement() {
    let t = translate("//@version=6\nindicator(\"My study\", overlay=true)\nplot(close)\n");
    has(
        &t.text,
        &[
            "indicator \"My study\"",
            "overlay",
            "plot chart.close \"Plot\"",
        ],
    );
    let t = translate("//@version=5\nstudy(\"Old\")\nplot(close)\n");
    has(&t.text, &["indicator \"Old\"", "pane"]);
}

#[test]
fn strategy_scripts_are_dropped() {
    assert_eq!(
        dropped("strategy.entry(\"L\", strategy.long)"),
        ["strategy.entry"]
    );
    let t = translate("//@version=5\nstrategy(\"S\")\nplot(close)\n");
    assert_eq!(t.dropped.first().map(|d| d.what.as_str()), Some("strategy"));
}

#[test]
fn inputs_carry_bounds_choices_and_sources() {
    let text = clean(
        "n = input.int(14, \"Length\", minval=2, maxval=200, step=1)\n\
         m = input.float(1.5, \"Mult\", step=0.5)\n\
         on = input.bool(true, \"On\")\n\
         kind = input.string(\"EMA\", \"Kind\", options=[\"SMA\", \"EMA\"])\n\
         src = input.source(hl2, \"Source\")\n\
         c = input.color(color.red, \"Color\")\n\
         v = kind == \"EMA\" ? ta.ema(src, n) : ta.sma(src, n)\n\
         plot(on ? v * m : na, color=c)",
    );
    has(
        &text,
        &[
            "input n = 14 min 2 max 200 step 1",
            "input m = 1.5 step 0.5",
            "input on_v = true",
            "input kind = \"EMA\" choices \"SMA\", \"EMA\"",
            "input src_field = \"hl2\" choices",
            "input c = #f23645",
            "else chart.ohlc4",
        ],
    );
}

#[test]
fn timeframe_inputs_become_fixed_with_a_note() {
    let t = pine("tf = input.timeframe(\"60\", \"TF\")\nplot(close)");
    assert_eq!(t.dropped.len(), 1, "{:#?}", t.dropped);
    assert_eq!(t.dropped[0].what, "input.timeframe");
}

#[test]
fn arithmetic_ternaries_and_na() {
    let text = clean(
        "a = (close - open) % 3\n\
         b = nz(a[1], 0) + nz(a)\n\
         c = na(b) ? 0 : math.max(b, -1) / math.sqrt(4)\n\
         d = close > open and not (high == low) or volume >= 1e3\n\
         plot(c)\n\
         plot(d ? 1 : 0, \"D\")",
    );
    has(
        &text,
        &[
            "ceil(",
            "floor(",
            "?? 0",
            "is_na(b)",
            "sqrt(4)",
            "chart.high == chart.low",
            "chart.volume >= 1000",
        ],
    );
}

#[test]
fn history_of_a_let_indexes_it() {
    let text = clean("x = ta.sma(close, 5)\nplot(x - x[2])\nplot(close[1] + hl2[3], \"P\")");
    has(&text, &["x - x[2]", "chart.close[1] + chart.hl2[3]"]);
}

#[test]
fn var_and_reassignment_make_vars_in_one_rule() {
    let text = clean(
        "var count = 0\n\
         count += 1\n\
         var float hi = na\n\
         hi := na(hi) ? high : math.max(hi, high)\n\
         plot(count)\n\
         plot(hi, \"Hi\")",
    );
    has(
        &text,
        &[
            "var count_v = 0",
            "on bar chart",
            "set count_v = count_v + 1",
            "is_na(hi)",
            "end",
        ],
    );
}

#[test]
fn history_of_a_var_uses_a_previous_value() {
    let text = clean("s = 0.0\ns := close > open ? 1 : -1\nplot(s - s[1])");
    has(&text, &["var s_prev", "set s_prev = s", "s - s_prev"]);
    let text = clean("t = 0.0\nt := t[1] + 1\nplot(t[2])");
    has(&text, &["t_prev2"]);
}

#[test]
fn history_of_a_var_is_missing_on_the_first_bar() {
    let text = clean("var n = 5\nn += 1\nplot(n - n[1])");
    has(&text, &["set n_prev = if first_bar then na else n"]);
    let text = clean("var float n = na\nn := nz(n[1]) + 1\nplot(n)");
    has(&text, &["set n_prev = n"]);
}

#[test]
fn var_with_a_series_start_sets_it_on_the_first_bar() {
    let text = clean("var float start = close\nplot(close - start)");
    has(
        &text,
        &[
            "var first_bar = true",
            "if first_bar then",
            "set start = chart.close",
            "set first_bar = false",
        ],
    );
}

#[test]
fn bar_index_counts_from_zero() {
    let text = clean("plot(bar_index % 2 == 0 ? close : na)");
    has(
        &text,
        &["var bar_index = -1", "set bar_index = bar_index + 1"],
    );
}

#[test]
fn if_else_and_switch_statements() {
    let text = clean(
        "state = 0\n\
         if close > open\n    state := 1\nelse if close < open\n    state := -1\nelse\n    state := 0\n\
         mode = switch\n    close > high[1] => 2\n    close < low[1] => -2\n    => 0\n\
         plot(state)\nplot(mode, \"M\")",
    );
    has(
        &text,
        &[
            "if chart.close > chart.open then",
            "elif chart.close < chart.open then",
            "else",
            "if chart.close > chart.high[1] then 2 else if",
        ],
    );
}

#[test]
fn switch_on_a_subject_compares_it() {
    let text = clean(
        "kind = input.string(\"a\", options=[\"a\", \"b\"])\n\
         v = switch kind\n    \"a\" => ta.sma(close, 3)\n    => ta.ema(close, 3)\n\
         plot(v)",
    );
    has(
        &text,
        &["if kind == \"a\" then sma(chart.close, 3) else ema(chart.close, 3)"],
    );
}

#[test]
fn for_loops_with_constant_bounds() {
    let text = clean("sum = 0.0\nfor i = 0 to 4\n    sum := sum + close[i]\nplot(sum / 5)");
    has(
        &text,
        &["for i in 0 to 4", "set sum_v = sum_v + chart.close[i]"],
    );
    assert_eq!(
        dropped("arr = 0\nfor x in arr\n    arr := 1\nplot(close)"),
        ["for ... in"]
    );
}

#[test]
fn unsupported_statements_are_listed() {
    let what = dropped("i = 0\nwhile i < 3\n    i += 1\nplot(close)");
    assert!(what.contains(&"while".to_owned()), "{what:?}");
    let what = dropped("varip int ticks = 0\nplot(close)");
    assert!(what.contains(&"varip".to_owned()), "{what:?}");
}
