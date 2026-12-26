use super::parse;
use crate::print;
use crate::tree::{BinaryOp, ExprKind, Item, Script, Stmt};

fn ok(text: &str) -> Script {
    let parsed = parse(text);
    assert!(
        !parsed.diagnostics.has_errors(),
        "{:#?}",
        parsed.diagnostics.0
    );
    parsed.tree.expect("tree")
}

fn codes(text: &str) -> Vec<String> {
    parse(text)
        .diagnostics
        .0
        .into_iter()
        .map(|d| d.code)
        .collect()
}

fn round_trip(text: &str) {
    let tree = ok(text);
    let printed = print(&tree);
    let mut again = ok(&printed);
    // The printer writes the default placement an indicator leaves out; the rest is the same tree
    let placed = |i: &Item| matches!(i, Item::Placement { .. });
    if !tree.items.iter().any(placed) {
        again.items.retain(|i| !placed(i));
    }
    assert_eq!(
        serde_json::to_value(&tree).unwrap(),
        serde_json::to_value(&again).unwrap(),
        "printed:\n{printed}"
    );
    assert_eq!(print(&ok(&printed)), printed, "the layout is stable");
    let json = serde_json::to_string(&tree).unwrap();
    let back: Script = serde_json::from_str(&json).unwrap();
    assert_eq!(print(&back), printed, "json round trip");
}

#[test]
fn parses_every_item() {
    let text = r#"
indicator "All of it"
description "d"
overlay
input fast = 9 min 2 max 100 step 1
input mode = "a" choices "a", "b"
input up = #26a65b
series hour = chart every 1h
let mid = (chart.high + chart.low) / 2
define z(x, n) = (x - sma(x, n)) / stdev(x, n)
var level: number = na daily
var hits = 0
on bar chart when mid > 1
  set hits = hits + 1
  if hits > 3 then
    set level = mid
  elif hits > 2 then
    set level = na
  else
    set level = 0
  end
  for i in 0 to fast
    set level = level + chart.close[i]
  end
end
plot mid "Mid" color up width 2 style step
hline 70 "Top" style dashed
fill "Mid", "Top" opacity 20%
marker mid > 3 "Hi" shape circle at above
background mid > 2 color red opacity 5%
"#;
    let tree = ok(text);
    assert_eq!(tree.items.len(), 16);
    let Some(Item::Rule(rule)) = tree.items.iter().find(|i| matches!(i, Item::Rule(_))) else {
        panic!("rule")
    };
    assert!(rule.when.is_some());
    assert!(matches!(
        rule.body.as_slice(),
        [Stmt::Set { .. }, Stmt::If { .. }, Stmt::Count { .. }]
    ));
    round_trip(text);
}

#[test]
fn precedence_and_parentheses() {
    let tree = ok("indicator \"p\"\nlet x = a + b * c - (d - e) and not f > g or h ?? 1\n");
    let Item::Let { value, .. } = &tree.items[0] else {
        panic!("let")
    };
    let ExprKind::Binary { op, .. } = &value.kind else {
        panic!("binary")
    };
    assert_eq!(*op, BinaryOp::Coalesce);
    let printed = print(&tree);
    assert!(
        printed.contains("let x = a + b * c - (d - e) and not (f > g) or h ?? 1"),
        "{printed}"
    );
    round_trip(
        "indicator \"p\"\nlet y = -(a + b) * -c\nlet z = (a - b) - c\nlet w = a - (b - c)\nlet v = if a then 1 else 2\nlet u = 3 + (if a then 1 else 2)\n",
    );
}

#[test]
fn keeps_comments() {
    let text = "# top\nindicator \"c\"\n# about x\nlet x = 1 # trailing\n\nvar v = 0\non bar chart\n  # inside\n  set v = 2\n  # last\nend\n# tail\n";
    let printed = print(&ok(text));
    for needle in [
        "# top",
        "# about x",
        "# trailing",
        "# inside",
        "# last",
        "# tail",
    ] {
        assert!(printed.contains(needle), "{needle} in\n{printed}");
    }
    round_trip(text);
}

#[test]
fn reports_errors_with_positions_and_recovers() {
    let parsed = parse(
        "indicator \"e\"\nlet x = (1 +\nlet y = 2\non bar chart\n  set 1\n  set y = 2\nend\n",
    );
    let codes: Vec<_> = parsed
        .diagnostics
        .0
        .iter()
        .map(|d| d.code.as_str())
        .collect();
    assert_eq!(codes, ["unexpected_token", "unexpected_token"]);
    let first = parsed.diagnostics.0[0].span.unwrap();
    assert_eq!((first.line, first.column), (3, 1));
    let tree = parsed.tree.unwrap();
    assert!(
        tree.items
            .iter()
            .any(|i| matches!(i, Item::Let { name, .. } if name == "y"))
    );
    let Some(Item::Rule(rule)) = tree.items.last() else {
        panic!("rule")
    };
    assert_eq!(rule.body.len(), 1);
}

#[test]
fn specific_errors() {
    let body = |text: &str| codes(&format!("indicator \"a\"\n{text}"));
    assert_eq!(codes("let x = 1"), ["unexpected_token"]);
    assert_eq!(body("jump\n"), ["unexpected_token"]);
    assert_eq!(body("let end = 1\n"), ["reserved_word"]);
    assert_eq!(body("let x = a < b < c\n"), ["chained_comparison"]);
    assert_eq!(body("series s = x every 0h\n"), ["invalid_timeframe"]);
    assert_eq!(body("on bar chart\n"), ["unexpected_end"]);
    assert_eq!(body("on bar chart\non bar x\nend\n"), ["unclosed_block"]);
    assert_eq!(body("on soon\nend\n"), ["unknown_event"]);
    assert_eq!(body("let x = f(a: 1, 2)\n"), ["positional_after_named"]);
    assert_eq!(body("indicator \"b\"\n"), ["duplicate_first_line"]);
    assert_eq!(body("var v: nope = 0\n"), ["unknown_type"]);
    assert_eq!(body("on bar chart\n  jump\nend\n"), ["unknown_statement"]);
}

#[test]
fn deep_nesting_is_refused_not_overflowed() {
    let text = format!(
        "indicator \"d\"\nlet x = {}1{}\n",
        "(".repeat(500),
        ")".repeat(500)
    );
    assert!(codes(&text).contains(&"too_deep".to_owned()));
}

#[test]
fn json_rejects_unknown_fields() {
    let good = r#"{"language":"nalgo-strategy/2","form":"indicator","name":"x","items":[]}"#;
    assert!(serde_json::from_str::<Script>(good).is_ok());
    let bad = good.replace("\"items\":[]", "\"items\":[],\"extra\":1");
    assert!(serde_json::from_str::<Script>(&bad).is_err());
}

#[cfg(not(feature = "strategy"))]
#[test]
fn a_strategy_is_refused_at_its_first_word() {
    let parsed = parse("strategy \"s\"\ncapital 1000\non start\n  buy x 1 lots\nend\n");
    assert!(parsed.tree.is_none());
    let [only] = parsed.diagnostics.0.as_slice() else {
        panic!("{:#?}", parsed.diagnostics.0)
    };
    assert_eq!(only.code, "unexpected_token");
    assert!(only.message.contains("`indicator`"), "{}", only.message);
    assert!(only.message.contains("`strategy`"), "{}", only.message);
    let stored = r#"{"language":"nalgo-strategy/2","name":"x","items":[]}"#;
    assert!(serde_json::from_str::<Script>(stored).is_err());
    // Its items, events, statements and functions are unknown inside an indicator
    for (text, code) in [
        ("capital 1000\n", "unexpected_token"),
        ("use indicator \"x\" version 1 as y\n", "unexpected_token"),
        ("on start\nend\n", "unknown_event"),
        ("on bar chart\n  notify \"x\"\nend\n", "unknown_statement"),
        (
            "on bar chart\n  for x in y\n  end\nend\n",
            "unexpected_token",
        ),
    ] {
        let found = codes(&format!("indicator \"i\"\n{text}"));
        assert_eq!(found.first().map(String::as_str), Some(code), "{text}");
    }
}
