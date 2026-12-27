use crate::print;
use crate::tree::{
    BinaryOp, Event, ExitKind, ExprKind, Item, Price, Script, SizeKind, Stmt, Strike,
};

use super::parse;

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
    // The printer writes the default product a strategy leaves out; the rest is the same tree
    if !tree.items.iter().any(|i| matches!(i, Item::Product { .. })) {
        let written = again
            .items
            .iter()
            .position(|i| matches!(i, Item::Product { .. }))
            .expect("the printer writes the default product");
        again.items.remove(written);
    }
    assert_eq!(
        serde_json::to_value(&tree).unwrap(),
        serde_json::to_value(&again).unwrap(),
        "printed:\n{printed}"
    );
    let again = ok(&printed);
    assert_eq!(print(&again), printed, "the layout is stable");
    let json = serde_json::to_string(&tree).unwrap();
    let back: Script = serde_json::from_str(&json).unwrap();
    assert_eq!(print(&back), printed, "json round trip");
}

#[test]
fn templates_round_trip() {
    for text in [
        include_str!("../samples/crossover.nsl"),
        include_str!("../samples/pair.nsl"),
        include_str!("../samples/rotation.nsl"),
    ] {
        round_trip(text);
    }
}

#[test]
fn parses_every_declaration() {
    let tree = ok(r#"
strategy "All of it"
description "d"
capital 100000
product delivery
input fast = 9 min 2 max 100 step 1
input mode = "a" choices "a", "b"
instrument index = "INDEX.X"
future fut = index expiry monthly 0
option upper = index expiry weekly 1 strike atm + 2 call
option lower = index expiry date 2026-10-27 strike atm - 1 put
option d = index expiry nearest 0 strike delta 0.3 call
option p = index expiry weekly 0 strike premium below 100 put
option k = index expiry weekly 0 strike 22000 call
universe u = members "INDEX.X"
universe l = "A.X", "B.X"
series bars = index every 5m
series daily = u every 1d
series t = upper every tick
let mid = (bars.high + bars.low) / 2
define z(x, n) = (x - sma(x, n)) / stdev(x, n)
var level: number = na daily
var hits = 0 per u
"#);
    assert_eq!(tree.items.len(), 21);
    let Item::Option { strike, .. } = &tree.items[8] else {
        panic!("option")
    };
    assert!(matches!(strike, Strike::Atm { .. }));
    round_trip(&print(&tree));
}

#[test]
fn parses_rules_and_statements() {
    let text = r#"
strategy "Rules"
on bar bars
  when x > 1
  buy stock 2 lots limit bars.close - 1
    as long
    group g all_or_none
    product intraday
    validity ioc
    after hedge filled
    cancel_after 2m
    stop_loss 20 points
    target 2% qty 50%
    target at 105 follow
    trail 10 points step 2 points after 20 money
    exit_at 15:00
    on_close bars
    tag "t"
  sell x risk 1% stop 99 limit 98
    stop_loss 1000 money
  exit long limit 101 qty 1 lots
  exit all
  cancel long
  modify long
    stop_loss at entry_price(long)
    limit 100
  protect g
    stop_loss 3000 money
    target 10%
  resolve upper
  set n = n + 1
  notify "filled {qty(long)}"
  stop_entries
  stop_strategy
  if a then
    exit long
  elif b then
    exit short
  else
    stop_entries
  end
  for s in top(5, u, by: change_pct(daily.close, 20))
    buy s value 10000
  end
end
on time 09:20 grace 5m
end
on every 5m
end
on exit any reason stop
end
on fill g
end
"#;
    let tree = ok(text);
    let Item::Rule(rule) = &tree.items[0] else {
        panic!("rule")
    };
    assert!(rule.when.is_some());
    let Stmt::Order(order) = &rule.body[0] else {
        panic!("order")
    };
    assert_eq!(order.size.kind, SizeKind::Lots);
    assert!(matches!(order.price, Price::Limit { .. }));
    assert_eq!(order.targets.len(), 2);
    assert_eq!(order.after.as_deref(), Some("hedge"));
    assert!(order.all_or_none);
    let trail = order.trail.as_ref().unwrap();
    assert_eq!(trail.after.as_ref().unwrap().kind, ExitKind::Money);
    assert_eq!(rule.body.len(), 14);
    let Item::Rule(rule) = &tree.items[1] else {
        panic!("rule")
    };
    assert!(matches!(rule.event, Event::Time { grace: Some(_), .. }));
    round_trip(text);
}

#[test]
fn precedence_and_parentheses() {
    let tree = ok("strategy \"p\"\nlet x = a + b * c - (d - e) and not f > g or h ?? 1\n");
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
        "strategy \"p\"\nlet y = -(a + b) * -c\nlet z = (a - b) - c\nlet w = a - (b - c)\nlet v = if a then 1 else 2\nlet u = 3 + (if a then 1 else 2)\n",
    );
}

#[test]
fn keeps_comments() {
    let text = "# top\nstrategy \"c\"\n# about x\nlet x = 1 # trailing\n\non start\n  # inside\n  set x = 2\n  # last\nend\nschedule\n  # in schedule\n  square_off 15:15\nend\n# tail\n";
    let tree = ok(text);
    let printed = print(&tree);
    for needle in [
        "# top",
        "# about x",
        "# trailing",
        "# inside",
        "# last",
        "# in schedule",
        "# tail",
    ] {
        assert!(printed.contains(needle), "{needle} in\n{printed}");
    }
    round_trip(text);
}

#[test]
fn reports_errors_with_positions_and_recovers() {
    let parsed = parse("strategy \"e\"\nlet x = (1 +\nlet y = 2\non bar b\n  buy x 1\nend\n");
    let codes: Vec<_> = parsed
        .diagnostics
        .0
        .iter()
        .map(|d| d.code.clone())
        .collect();
    assert_eq!(codes, vec!["unexpected_token", "unexpected_token"]);
    let first = parsed.diagnostics.0[0].span.unwrap();
    assert_eq!((first.line, first.column), (3, 1));
    let tree = parsed.tree.unwrap();
    assert!(
        tree.items
            .iter()
            .any(|i| matches!(i, Item::Let { name, .. } if name == "y"))
    );
}

#[test]
fn specific_errors() {
    assert_eq!(codes("let x = 1"), vec!["unexpected_token"]);
    assert_eq!(
        codes("strategy \"a\"\nlet end = 1\n"),
        vec!["reserved_word"]
    );
    assert_eq!(
        codes("strategy \"a\"\nlet x = a < b < c\n"),
        vec!["chained_comparison"]
    );
    assert_eq!(
        codes("strategy \"a\"\nseries s = x every 0h\n"),
        vec!["invalid_timeframe"]
    );
    assert_eq!(codes("strategy \"a\"\non start\n"), vec!["unexpected_end"]);
    assert_eq!(
        codes("strategy \"a\"\non start\non day_start\nend\n"),
        vec!["unclosed_block"]
    );
    assert_eq!(
        codes("strategy \"a\"\non start\n  buy x 1 lots as a as b\nend\n"),
        vec!["duplicate_option"]
    );
    assert_eq!(
        codes("strategy \"a\"\non soon\nend\n"),
        vec!["unknown_event"]
    );
    assert_eq!(
        codes("strategy \"a\"\nlet x = f(a: 1, 2)\n"),
        vec!["positional_after_named"]
    );
    assert_eq!(
        codes("strategy \"a\"\nstrategy \"b\"\n"),
        vec!["duplicate_first_line"]
    );
    assert_eq!(
        codes("strategy \"a\"\non start\n  jump\nend\n"),
        vec!["unknown_statement"]
    );
    assert_eq!(
        codes("strategy \"a\"\nschedule\n  days mon, funday\nend\n"),
        vec!["unknown_weekday"]
    );
}

#[test]
fn deep_nesting_is_refused_not_overflowed() {
    let text = format!(
        "strategy \"d\"\nlet x = {}1{}\n",
        "(".repeat(500),
        ")".repeat(500)
    );
    assert!(codes(&text).contains(&"too_deep".to_owned()));
}

#[test]
fn json_rejects_unknown_fields() {
    let bad = r#"{"language":"nalgo-strategy/1","name":"x","items":[],"extra":1}"#;
    assert!(serde_json::from_str::<Script>(bad).is_err());
}

#[test]
fn the_older_word_for_money_still_reads() {
    let text = "strategy \"m\"\non start\n  buy x 1 lots\n    stop_loss 500 inr\nend\n";
    let tree = ok(text);
    assert!(print(&tree).contains("stop_loss 500 money"));
    let stored = serde_json::to_string(&tree)
        .unwrap()
        .replace("\"kind\":\"money\"", "\"kind\":\"inr\"");
    assert!(stored.contains("\"inr\""));
    let back: Script = serde_json::from_str(&stored).unwrap();
    assert_eq!(print(&back), print(&tree));
}
