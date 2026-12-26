use serde_json::Value;

use super::super::BAR_FIELDS;
use super::*;
use crate::Spot;
use crate::abi::{nalgo_chart_free, nalgo_chart_new};

const OPEN: f64 = 1_792_122_300_000.0;
const MIN: f64 = 60_000.0;

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
    let input = host.numbers(100 * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let mid = 24_600.0 + (i as f64 * 0.4).sin() * 20.0;
        bar.copy_from_slice(&[
            OPEN + i as f64 * MIN,
            mid,
            mid + 5.0,
            mid - 5.0,
            mid + 1.0,
            1.0,
        ]);
    }
    host.load(100, true);
    host
}

fn text(host: &mut ChartHost, value: &str) -> usize {
    host.text_input(value.len())
        .copy_from_slice(value.as_bytes());
    value.len()
}

fn out(host: &ChartHost) -> Value {
    serde_json::from_slice(host.out()).unwrap()
}

#[test]
fn a_tool_picked_by_name_places_a_drawing_and_unknown_names_stop_drawing() {
    let mut host = host();
    let name = b"longPosition";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    for (x, y) in [(300.0, 200.0), (450.0, 150.0)] {
        host.pointer(0, 1, 0, Spot::untimed(x, y));
        host.pointer(2, 1, 0, Spot::untimed(x, y));
    }
    assert_eq!(host.chart.drawings().len(), 1);
    assert_eq!(host.chart.drawings()[0].points.len(), 3);
    let name = b"segment";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    let name = b"spline";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(!host.set_tool(name.len()));
    assert_eq!(host.chart.tool(), None);
    assert!(!host.set_tool(0));
}

#[test]
fn the_brush_picked_by_name_draws_a_stroke() {
    let mut host = host();
    let name = b"brush";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    host.pointer(0, 1, 0, Spot::untimed(200.0, 200.0));
    for i in 1..40 {
        host.pointer(
            1,
            1,
            0,
            Spot::untimed(200.0 + f64::from(i) * 5.0, 200.0 + f64::from(i % 7) * 4.0),
        );
    }
    host.pointer(2, 1, 0, Spot::untimed(395.0, 224.0));
    let drawings = host.chart.drawings();
    assert_eq!(drawings.len(), 1);
    assert!(drawings[0].points.len() > 2);
}

#[test]
fn drawing_history_runs_through_the_host() {
    let mut host = host();
    assert!(!host.undo());
    assert!(!host.copy_drawing());
    let name = b"segment";
    host.text_input(name.len()).copy_from_slice(name);
    host.set_tool(name.len());
    for (x, y) in [(200.0, 200.0), (400.0, 150.0)] {
        host.pointer(0, 1, 0, Spot::untimed(x, y));
        host.pointer(2, 1, 0, Spot::untimed(x, y));
    }
    assert!(host.copy_drawing());
    assert!(host.paste_drawing());
    assert_eq!(host.chart.drawings().len(), 2);
    assert!(host.undo());
    assert_eq!(host.chart.drawings().len(), 1);
    assert!(host.redo());
    assert!(!host.redo());
}

#[test]
fn drawings_round_trip_and_drop_unusable_ones() {
    let mut host = host();
    let t = OPEN as i64 + 10 * 60_000;
    let raw = format!(
        r#"[{{"id":"d1","tool":"segment","points":[{{"timestamp":{t},"value":24600}},
        {{"timestamp":{},"value":24620}}]}},{{"id":"","tool":"segment","points":[]}}]"#,
        t + 600_000
    );
    let n = text(&mut host, &raw);
    assert_eq!(host.set_drawings(n), 1);
    let len = host.drawings();
    assert_eq!(len, host.out().len());
    let back = out(&host);
    assert_eq!(back[0]["id"], "d1");
    assert_eq!(back[0]["tool"], "segment");
    let n = text(&mut host, "not json");
    assert_eq!(host.set_drawings(n), 0);
    assert_eq!(host.chart.drawings().len(), 1);
}

#[test]
fn selecting_a_drawing_queues_its_id() {
    let mut host = host();
    let t = OPEN as i64 + 40 * 60_000;
    let raw = format!(
        r#"[{{"id":"d1","tool":"horizontalStraightLine","points":[{{"timestamp":{t},"value":24600}}]}}]"#
    );
    let n = text(&mut host, &raw);
    assert_eq!(host.set_drawings(n), 1);
    let y = host.chart.frame().price.y_of(24_600.0);
    let down = host.pointer(0, 1, 0, Spot::untimed(300.0, y));
    host.pointer(2, 1, 0, Spot::untimed(300.0, y));
    assert_ne!(down.0 & Flags::EVENT, 0);
    assert_eq!(host.next_event(), Some(8));
    let fields: Value = serde_json::from_slice(host.event_text()).unwrap();
    assert_eq!(fields["id"], "d1");
}

#[test]
fn a_change_to_drawings_tells_the_host_to_save() {
    let h = nalgo_chart_new();
    let host = unsafe { &mut *h };
    let saved = r#"[{"id":"a","tool":"arrowUp","points":[{"timestamp":1,"value":2}]}]"#;
    let write = |doc: &str| {
        let host = unsafe { &mut *h };
        host.text_input(doc.len()).copy_from_slice(doc.as_bytes());
        u32::try_from(doc.len()).unwrap()
    };
    write(saved);
    assert_eq!(host.set_drawings(saved.len()), 1);
    let n = write(r#"{"id":"a","locked":true}"#);
    let flags = nalgo_chart_edit_drawings(h, n);
    assert_ne!(flags & crate::Flags::DRAWINGS_CHANGED, 0);
    let n = write(r#"{"id":"a","locked":true}"#);
    assert_eq!(
        nalgo_chart_edit_drawings(h, n) & crate::Flags::DRAWINGS_CHANGED,
        0
    );
    let n = write("[]x");
    assert_eq!(nalgo_chart_edit_drawings(h, n), 0);
    nalgo_chart_free(h);
}
