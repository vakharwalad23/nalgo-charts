use super::*;
use crate::plugin::{Hooks, Plugin};

#[derive(Debug, Default)]
struct Rows(f64);

impl Plugin for Rows {
    fn id(&self) -> &'static str {
        "rows"
    }

    fn hooks(&self) -> Hooks {
        Hooks::default()
    }

    fn save(&self) -> Json {
        Json::object([("rows", Json::Number(self.0))])
    }

    fn restore(&mut self, _: &mut Chart, state: &Json) {
        self.0 = state.get("rows").and_then(Json::number).unwrap_or(1.0);
    }
}

fn chart(rows: f64) -> Chart {
    Chart::new("1m", 60_000).with(Rows(rows))
}

fn rows(c: &Chart) -> Option<f64> {
    c.plugin::<Rows>().map(|r| r.0)
}

#[test]
fn a_saved_chart_comes_back_the_same() {
    let mut c = chart(24.0);
    c.set_pane_share("rsi", Some(0.3));
    let text = c.save_state().to_string();
    assert_eq!(
        text,
        r#"{"version":1,"panes":{"rsi":0.3},"plugins":{"rows":{"rows":24}}}"#
    );
    let mut other = chart(8.0);
    other.set_pane_share("macd", Some(0.2));
    assert!(other.restore_state(&Json::parse(&text).unwrap()));
    assert_eq!(rows(&other), Some(24.0));
    assert_eq!(
        (other.pane_share("rsi"), other.pane_share("macd")),
        (Some(0.3), None)
    );
    assert_eq!(other.save_state().to_string(), text);
}

#[test]
fn the_state_of_a_plugin_the_chart_lacks_is_kept() {
    let saved = r#"{"version":1,"panes":{},"plugins":{"orders":{"on":[1,null]}}}"#;
    let mut c = Chart::new("1m", 60_000);
    assert!(c.restore_state(&Json::parse(saved).unwrap()));
    assert_eq!(c.save_state().to_string(), saved);
    // A second document takes the place of the first
    let empty = r#"{"version":1,"panes":{},"plugins":{}}"#;
    assert!(c.restore_state(&Json::parse(empty).unwrap()));
    assert_eq!(c.save_state().to_string(), empty);
}

#[test]
fn what_does_not_read_falls_back_without_losing_the_rest() {
    let mut c = chart(8.0);
    for not in ["[]", "null", "{}", r#"{"version":"x"}"#] {
        assert!(!c.restore_state(&Json::parse(not).unwrap()), "{not}");
    }
    assert_eq!(rows(&c), Some(8.0), "nothing changed");
    let odd = r#"{"version":9,"panes":{"a":"tall","b":0.4},"plugins":{"rows":{"rows":"many"}}}"#;
    assert!(c.restore_state(&Json::parse(odd).unwrap()));
    assert_eq!((c.pane_share("a"), c.pane_share("b")), (None, Some(0.4)));
    assert_eq!(rows(&c), Some(1.0), "its default");
    assert!(c.restore_state(&Json::parse(r#"{"version":1}"#).unwrap()));
    assert_eq!(rows(&c), Some(1.0), "a plugin that is not named stays");
}
