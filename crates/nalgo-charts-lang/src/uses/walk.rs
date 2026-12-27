//! Reads a strategy in its stored form: the calls of used indicators and the names items
//! mention.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::tree::{Expr, Strategy};

/// A call of a used indicator and the titles read from it.
pub(super) struct Call {
    pub target: Expr,
    pub titles: HashSet<String>,
}

// Calls are found in the stored form, which reaches every expression without a walker per
// statement kind
pub(super) fn find_calls(tree: &Strategy, aliases: &HashSet<String>) -> HashMap<String, Call> {
    let mut calls = HashMap::new();
    if let Ok(json) = serde_json::to_value(tree) {
        walk(&json, aliases, &mut calls);
    }
    calls
}

fn walk(v: &serde_json::Value, aliases: &HashSet<String>, calls: &mut HashMap<String, Call>) {
    match v {
        serde_json::Value::Object(map) => {
            if map.get("expr").and_then(|e| e.as_str()) == Some("method")
                && let Some(target) = map.get("target")
                && target.get("expr").and_then(|e| e.as_str()) == Some("call")
                && target
                    .get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| aliases.contains(n))
                && let Ok(expr) = serde_json::from_value::<Expr>(target.clone())
            {
                let title = map
                    .get("args")
                    .and_then(|a| a.get(0))
                    .and_then(|a| a.get("value"))
                    .and_then(|t| t.as_str());
                let call = calls.entry(target.to_string()).or_insert(Call {
                    target: expr,
                    titles: HashSet::new(),
                });
                if let Some(t) = title {
                    call.titles.insert(t.to_owned());
                }
            }
            for value in map.values() {
                walk(value, aliases, calls);
            }
        }
        serde_json::Value::Array(list) => {
            for value in list {
                walk(value, aliases, calls);
            }
        }
        _ => {}
    }
}

/// Names a stored item or expression mentions; more than it reads, which only keeps extra.
fn mentions(v: &serde_json::Value, out: &mut HashSet<String>) {
    match v {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                if matches!(key.as_str(), "name" | "var" | "series" | "source")
                    && let Some(s) = value.as_str()
                {
                    out.insert(s.to_owned());
                }
                mentions(value, out);
            }
        }
        serde_json::Value::Array(list) => {
            for value in list {
                mentions(value, out);
            }
        }
        _ => {}
    }
}

pub(super) fn mentioned<T: Serialize>(value: &T) -> HashSet<String> {
    let mut out = HashSet::new();
    if let Ok(json) = serde_json::to_value(value) {
        mentions(&json, &mut out);
    }
    out
}
