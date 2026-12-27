use serde_json::Value;

use super::super::BAR_FIELDS;
use super::super::events::EventKind;
use super::*;
use crate::host::Flags;

const OPEN: f64 = 1_792_122_300_000.0;
const MIN: f64 = 60_000.0;

// Two tops at 110 with a low at 104 between them; the last bar still forms
fn closes() -> Vec<f64> {
    let legs = [
        (0, 100.0),
        (20, 110.0),
        (35, 104.0),
        (50, 110.0),
        (58, 105.2),
    ];
    legs.windows(2)
        .flat_map(|w| {
            let ((i0, p0), (i1, p1)) = (w[0], w[1]);
            (i0..i1).map(move |i| p0 + (p1 - p0) * f64::from(i - i0) / f64::from(i1 - i0))
        })
        .collect()
}

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(900.0, 500.0);
    let closes = closes();
    let input = host.numbers(closes.len() * BAR_FIELDS);
    for (i, (bar, c)) in input
        .as_chunks_mut::<BAR_FIELDS>()
        .0
        .iter_mut()
        .zip(&closes)
        .enumerate()
    {
        bar.copy_from_slice(&[OPEN + i as f64 * MIN, *c, c + 0.2, c - 0.2, *c, 100.0]);
    }
    host.load(closes.len(), true);
    host
}

fn next(host: &mut ChartHost) -> Option<(EventKind, Value)> {
    let kind = host.next_event()?;
    Some((kind, serde_json::from_slice(host.event_text()).unwrap()))
}

fn top_id(host: &ChartHost) -> f64 {
    let mut scan = nalgo_charts::patterns::PatternScan::new(&[Scale::Medium], false);
    let bars = host.chart.bars();
    scan.run(&bars.as_slice()[..bars.closed()]);
    scan.shown((0, 100), 1, 5)[0].id as f64
}

#[test]
fn a_focused_pattern_queues_its_fields_and_then_its_breakout() {
    let mut host = host();
    let id = top_id(&host);
    assert!(!host.focus_pattern(id), "hidden patterns are not found");
    host.set_patterns(0b010, 5);
    assert!(host.focus_pattern(id));
    let (kind, fields) = next(&mut host).unwrap();
    assert_eq!(kind, 9);
    assert_eq!(fields["id"].as_f64(), Some(id));
    assert_eq!(fields["kind"], "double_top");
    assert_eq!(fields["label"], "Double top");
    assert_eq!(fields["scale"], "medium");
    assert_eq!(fields["stage"], "forming");
    assert_eq!(fields["expected"], "down");
    assert!(fields["direction"].is_null());
    assert!(fields["breakout"].is_string());

    let last = OPEN + 57.0 * MIN;
    assert_eq!(host.tick(last + 1.0, 101.0, 1.0).0 & Flags::EVENT, 0);
    assert_ne!(host.tick(last + MIN, 101.0, 1.0).0 & Flags::EVENT, 0);
    let (_, fields) = next(&mut host).unwrap();
    assert_eq!(fields["stage"], "breakout");
    assert_eq!(fields["direction"], "down");
}

#[test]
fn a_pattern_is_copied_and_let_go() {
    let mut host = host();
    host.set_patterns(0b111, 1);
    assert!(!host.copy_pattern());
    let id = top_id(&host);
    assert!(host.focus_pattern(id));
    assert!(host.copy_pattern());
    assert!(host.clear_pattern());
    assert!(!host.clear_pattern());
    for bad in [-1.0, 1.5, f64::NAN, f64::INFINITY] {
        assert!(!host.focus_pattern(bad), "{bad}");
    }
}

#[test]
fn no_selection_is_a_null_id() {
    let none = PatternEvent::Selected(None);
    assert_eq!(none.data().to_string(), r#"{"id":null}"#);
}
