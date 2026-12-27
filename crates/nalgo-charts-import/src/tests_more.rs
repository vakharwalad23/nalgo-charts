use super::tests::{clean, dropped, has, pine};

#[test]
fn one_expression_functions_become_defines() {
    let text = clean("f(a, b) => (a - b) / b\nplot(f(close, open))\nplot(f(high, low), \"H\")");
    has(
        &text,
        &["define f(a, b) = (a - b) / b", "f(chart.close, chart.open)"],
    );
}

#[test]
fn functions_with_a_length_parameter_are_substituted() {
    let text = clean("avg(s, n) => ta.sma(s, n)\nplot(avg(close, 10))");
    has(&text, &["sma(chart.close, 10)"]);
    assert!(!text.contains("define"), "{text}");
}

#[test]
fn functions_with_locals_and_statements() {
    let text = clean(
        "z(s, n) =>\n    m = ta.sma(s, n)\n    d = ta.stdev(s, n)\n    (s - m) / d\n\
         g(x) =>\n    r = 0\n    if x > 0\n        r := 1\n    r\n\
         plot(z(close, 20))\nplot(g(close - open), \"G\")",
    );
    has(
        &text,
        &[
            "(chart.close - sma(chart.close, 20)) / stdev(chart.close, 20)",
            "set r = 0",
            "set g = r",
        ],
    );
}

#[test]
fn recursion_is_dropped() {
    let what = dropped("f(x) => x > 0 ? f(x - 1) : 0\nplot(f(3))");
    assert!(what.contains(&"recursion".to_owned()), "{what:?}");
}

#[test]
fn ta_functions_map_to_the_catalog() {
    let text = clean(
        "plot(ta.rsi(close, 14))\n\
         [m, s, h] = ta.macd(close, 12, 26, 9)\nplot(h, \"H\")\n\
         plot(ta.atr(14), \"A\")\n\
         plot(ta.cci(hlc3, 20), \"C\")\n\
         plot(ta.vwma(close, 20), \"V\")\n\
         plot(ta.change(close, 2), \"Ch\")\n\
         plot(ta.cum(volume), \"Cum\")",
    );
    has(
        &text,
        &[
            "rsi(chart.close, 14)",
            "macd(chart.close, 12, 26, 9).hist",
            "atr(chart, 14)",
            "cci(chart, 20)",
            "change(chart.close, 2)",
            "cum(chart.volume)",
        ],
    );
}

#[test]
fn cci_and_mfi_need_the_typical_price() {
    let what = dropped("plot(ta.cci(close, 20))");
    assert_eq!(what, ["ta.cci"]);
}

#[test]
fn roc_is_written_in_percent_points() {
    let text = clean("plot(ta.roc(close, 9))");
    has(&text, &["roc(chart.close, 9) * 100"]);
}

#[test]
fn supertrend_direction_is_negated() {
    let text = clean("[st, dir] = ta.supertrend(3, 10)\nplot(dir < 0 ? st : na)");
    has(
        &text,
        &[
            "-supertrend(chart, 10, 3).direction",
            "supertrend(chart, 10, 3).line",
        ],
    );
}

#[test]
fn highestbars_reads_aroon() {
    let text = clean("plot(ta.highestbars(high, 10))\nplot(ta.lowestbars(low, 10), \"L\")");
    has(&text, &["aroon(chart, 9).up", "aroon(chart, 9).down"]);
}

#[test]
fn crossings_of_values_and_vars() {
    let text = clean("plot(ta.crossover(close, ta.sma(close, 5)) ? 1 : 0)");
    has(&text, &["crosses_above(chart.close, sma(chart.close, 5))"]);
    let text = clean("var lvl = 0.0\nlvl := high\nplot(ta.crossunder(close, lvl) ? 1 : 0)");
    has(&text, &["chart.close < lvl and chart.close[1] >= lvl_prev"]);
}

#[test]
fn pivots_and_value_when() {
    let text = clean(
        "ph = ta.pivothigh(high, 3, 2)\nlast = ta.valuewhen(not na(ph), high[2], 0)\n\
         plot(last)\nplot(ta.barssince(close > open), \"B\")",
    );
    has(
        &text,
        &[
            "chart.high[2] >= highest(chart.high[2 + 1], 3)",
            "chart.high[2] > highest(chart.high, 2)",
            "value_when(",
            "bars_since(",
        ],
    );
}

#[test]
fn daily_security_reads_a_daily_series() {
    let text = clean("d = request.security(syminfo.tickerid, \"D\", ta.sma(close, 3))\nplot(d)");
    has(&text, &["series day = chart every 1d", "sma(day.close, 3)"]);
}

#[test]
fn previous_day_with_lookahead_reads_the_previous_session() {
    let text = clean(
        "h = request.security(syminfo.tickerid, \"D\", high[1], lookahead=barmerge.lookahead_on)\nplot(h)",
    );
    has(&text, &["prev_session_high(chart)"]);
}

#[test]
fn other_symbols_are_dropped() {
    let what = dropped("x = request.security(\"X:ACME\", \"D\", close)\nplot(x)");
    assert!(what.contains(&"request.security".to_owned()), "{what:?}");
}

#[test]
fn plots_carry_color_width_style_and_titles() {
    let text = clean(
        "plot(close, \"C\", color=color.new(color.blue, 50), linewidth=3, style=plot.style_histogram)\n\
         plot(open, \"C\", color=#ff000080)\n\
         plot(high, title=\"Step\", style=plot.style_stepline)",
    );
    has(
        &text,
        &[
            "plot chart.close \"C\" color #2962ff width 3 style histogram",
            "plot chart.open \"C 2\" color #ff0000",
            "style step",
        ],
    );
}

#[test]
fn hlines_fills_shapes_and_backgrounds() {
    let text = clean(
        "a = hline(70, \"Up\", linestyle=hline.style_dotted)\nb = hline(30, \"Down\")\n\
         fill(a, b, color=color.new(color.purple, 80))\n\
         plotshape(close > open, \"Bull\", shape.triangleup, location.belowbar, color.green, text=\"B\")\n\
         plotchar(close < open, \"Bear\", \"x\", location.abovebar)\n\
         bgcolor(close > open ? color.new(color.green, 90) : na)",
    );
    has(
        &text,
        &[
            "hline 70 \"Up\" style dotted",
            "fill \"Up\", \"Down\" color #9c27b0 opacity 20%",
            "marker chart.close > chart.open \"B\" shape triangle_up at below color #4caf50",
            "marker chart.close < chart.open \"x\" shape label at above",
            "background chart.close > chart.open color #4caf50 opacity 10%",
        ],
    );
}

#[test]
fn plot_offsets_are_listed() {
    let t = pine("plot(close, offset=2)");
    assert_eq!(t.dropped.len(), 1, "{:#?}", t.dropped);
    assert_eq!(t.dropped[0].what, "plot offset");
    has(&t.text, &["plot chart.close"]);
}

#[test]
fn drawing_objects_and_alerts_are_dropped() {
    let what = dropped(
        "label.new(bar_index, high, \"x\")\nvar line l = na\nbox.new(0, 1, 2, 3)\n\
         alertcondition(close > open, \"A\")\nplot(close)",
    );
    assert_eq!(what, ["label.new", "line", "box.new", "alertcondition"]);
}

#[test]
fn unknown_names_and_functions_are_dropped_with_their_dependents() {
    let t = pine("x = ta.someday(close)\ny = x * 2\nplot(y)\nplot(close, \"C\")");
    let lines: Vec<u32> = t.dropped.iter().map(|d| d.line).collect();
    assert_eq!(lines, [3, 4, 5], "{:#?}", t.dropped);
    assert_eq!(t.dropped[0].what, "ta.someday");
    has(&t.text, &["plot chart.close \"C\""]);
}

#[test]
fn line_continuations_and_comments() {
    let text = clean(
        "// a comment\nx = close +\n     open // trailing\ny = math.max(x,\n  high)\nplot(y)",
    );
    has(
        &text,
        &[
            "let x = chart.close + chart.open",
            "let y = max(x, chart.high)",
        ],
    );
}

#[test]
fn empty_and_garbled_input_still_gives_text() {
    let t = super::translate("");
    assert!(
        nalgo_charts_lang::parse(&t.text)
            .diagnostics
            .0
            .iter()
            .all(|d| !d.is_error()),
        "{}",
        t.text
    );
    let t = super::translate("//@version=5\nindicator(\"x\")\nplot(close +* 2)\n)))\n");
    assert!(!t.dropped.is_empty());
    assert!(
        nalgo_charts_lang::parse(&t.text)
            .diagnostics
            .0
            .iter()
            .all(|d| !d.is_error()),
        "{}",
        t.text
    );
}

#[test]
fn deep_nesting_is_refused_without_overflowing() {
    for (open, close) in [("(", ")"), ("-", ""), ("not ", ""), ("a ? ", " : 1")] {
        let deep = format!(
            "//@version=5\nindicator(\"x\")\nplot({}1{})\n",
            open.repeat(20_000),
            close.repeat(20_000)
        );
        let t = super::translate(&deep);
        assert!(nalgo_charts_lang::parse(&t.text).tree.is_some());
    }
    let blocks = format!(
        "//@version=5\nindicator(\"x\")\nx = 0\n{}",
        (0..2_000)
            .map(|i| format!("{}if close > 1\n", "    ".repeat(i)))
            .collect::<String>()
    );
    super::translate(&blocks);
    let mut chain = String::from("//@version=5\nindicator(\"x\")\nf0(x) => x + 1\n");
    for i in 1..3_000 {
        chain.push_str(&format!("f{i}(x) =>\n    y = f{}(x)\n    y + 1\n", i - 1));
    }
    chain.push_str("plot(f2999(close))\n");
    let t = super::translate(&chain);
    assert!(nalgo_charts_lang::parse(&t.text).tree.is_some());
    let mut wide = String::from("//@version=5\nindicator(\"x\")\ng0(x) => x + 1\n");
    let mut lets = String::from("v0 = close\n");
    for i in 1..40 {
        wide.push_str(&format!("g{i}(x) => g{p}(x) * g{p}(x + 1)\n", p = i - 1));
        lets.push_str(&format!("v{i} = v{p} + v{p}\n", p = i - 1));
    }
    wide.push_str("plot(g39(close))\n");
    lets.push_str("plot(v39)\n");
    let t = super::translate(&wide);
    assert!(t.text.len() < 200_000, "{}", t.text.len());
    let t = super::translate(&format!("//@version=5\nindicator(\"x\")\n{lets}"));
    assert!(t.text.len() < 200_000, "{}", t.text.len());
}
