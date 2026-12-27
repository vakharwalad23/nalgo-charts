use super::*;
use serde_json::json;

fn read(raw: &serde_json::Value) -> Json {
    Json::parse(&raw.to_string()).unwrap()
}

#[test]
fn stored_drawings_round_trip_in_the_web_shape() {
    let raw = json!({
        "id": "d1",
        "tool": "horizontalRayLine",
        "points": [{"timestamp": 1_792_122_300_000_i64, "value": 24_510.5},
                   {"timestamp": 1_792_122_360_000_i64, "value": 24_510.5}]
    });
    let d = parse_drawing(&read(&raw)).unwrap();
    assert_eq!(d.tool, DrawingTool::HorizontalRayLine);
    let written = Json::from(&d).to_string();
    assert_eq!(
        written,
        r#"{"id":"d1","tool":"horizontalRayLine","points":[{"timestamp":1792122300000,"value":24510.5},{"timestamp":1792122360000,"value":24510.5}]}"#
    );
    assert_eq!(parse_drawing(&Json::parse(&written).unwrap()), Some(d));
}

#[test]
fn unusable_drawings_are_refused() {
    let point = json!({"timestamp": 1, "value": 2});
    let cases = [
        json!({"id": "", "tool": "segment", "points": [point, point]}),
        json!({"id": "x".repeat(65), "tool": "segment", "points": [point, point]}),
        json!({"id": "a", "tool": "spline", "points": [point, point]}),
        json!({"id": "a", "tool": "segment", "points": [point]}),
        json!({"id": "a", "tool": "segment", "points": [point, {"timestamp": 1}]}),
        json!({"id": "a", "tool": "nalgoText", "points": [point], "text": "  "}),
        json!({"id": "a", "tool": "nalgoText", "points": [point]}),
        json!([1, 2]),
    ];
    for raw in &cases {
        assert_eq!(parse_drawing(&read(raw)), None, "{raw}");
    }
}

#[test]
fn notes_are_cut_to_the_longest_kept_text() {
    let raw = json!({
        "id": "n", "tool": "nalgoText",
        "points": [{"timestamp": 1, "value": 2}],
        "text": "a".repeat(200),
    });
    assert_eq!(
        parse_drawing(&read(&raw)).unwrap().text.unwrap().len(),
        MAX_NOTE_LENGTH
    );
    let list = json!([raw, {"id": "bad"}]);
    assert_eq!(parse_drawings(&read(&list)).len(), 1);
}

#[test]
fn every_tool_has_a_name_and_a_point_count() {
    assert_eq!(DrawingTool::from_name("spline"), None);
    assert_eq!(DrawingTool::from_name(""), None);
    for tool in DrawingTool::ALL {
        assert_eq!(DrawingTool::from_name(tool.name()), Some(tool));
        assert!((1..=6).contains(&tool.points()));
    }
}

#[test]
fn a_style_and_a_lock_are_kept_and_a_bad_style_falls_back() {
    let raw = json!({
        "id": "s", "tool": "nalgoEllipse",
        "points": [{"timestamp": 1, "value": 2}, {"timestamp": 3, "value": 4}],
        "style": {"color": "#11223344", "width": 3, "dash": "dotted", "fill": false, "labels": true},
        "locked": true,
    });
    let d = parse_drawing(&read(&raw)).unwrap();
    assert!(d.locked);
    assert_eq!(d.style.width, Some(3.0));
    assert_eq!(d.style.dash, Some(crate::paint::Dash::Dotted));
    assert_eq!((d.style.fill, d.style.labels), (Some(false), Some(true)));
    let written: serde_json::Value = serde_json::from_str(&Json::from(&d).to_string()).unwrap();
    assert_eq!(written, raw);
    for style in [json!({"width": 9}), json!({"color": "red"}), json!(3)] {
        let mut raw = raw.clone();
        raw["style"] = style;
        let d = parse_drawing(&read(&raw)).unwrap();
        assert_eq!(d.style, DrawingStyle::default());
    }
}

#[test]
fn a_line_keeps_its_label_and_a_measure_drops_one() {
    let point = json!({"timestamp": 1, "value": 2.0});
    let stored = |tool: &str, text: &str| json!({"id": "a", "tool": tool, "points": [point, point], "text": text});
    let label = |raw| parse_drawing(&read(&raw)).unwrap().text;
    let line = label(stored("segment", "R3 1249.45"));
    assert_eq!(line.as_deref(), Some("R3 1249.45"));
    assert_eq!(label(stored("segment", " ")), None);
    assert_eq!(label(stored("nalgoMeasure", "R3")), None);
}
