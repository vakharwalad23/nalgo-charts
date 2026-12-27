use super::*;
use crate::support::{edit, held};
use crate::{DrawingTool, Prim};
use crate::{Drawings, DrawingsChart, ID};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{
    ChartEvent, Key, Modifiers, Pointer, PointerKind, PointerType, Response,
};
use nalgo_charts_core::paint::{Dash, Op, Point, Recorder, Rgba};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| Bar {
            time: OPEN + i * MIN,
            open: 100.0,
            high: 110.0,
            low: 90.0,
            close: 101.0,
            volume: 1.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Drawings::default());
    c.resize(900.0, 500.0);
    c.load(bars, true);
    c
}

fn mouse(c: &mut Chart, kind: PointerKind, x: f64, y: f64) -> Response {
    c.pointer(Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    })
}

fn click(c: &mut Chart, x: f64, y: f64) -> Response {
    let r = mouse(c, PointerKind::Down, x, y);
    mouse(c, PointerKind::Up, x, y);
    r
}

fn press(c: &mut Chart, code: &str) -> Response {
    c.key(&Key {
        code: code.into(),
        modifiers: Modifiers::default(),
        repeat: false,
    })
}

fn place(c: &mut Chart, tool: DrawingTool, points: &[(f64, f64)]) -> String {
    c.set_tool(Some(tool));
    for (x, y) in points {
        click(c, *x, *y);
    }
    c.drawings().last().unwrap().id.clone()
}

fn strokes(c: &Chart) -> Vec<(f64, Rgba, Dash)> {
    let mut r = Recorder::default();
    c.render(&mut r);
    r.ops
        .iter()
        .filter_map(|op| match op {
            Op::Stroke(_, s) => Some((s.width, s.color, s.dash)),
            _ => None,
        })
        .collect()
}

fn texts(c: &Chart) -> Vec<String> {
    let mut r = Recorder::default();
    c.render(&mut r);
    r.ops
        .iter()
        .filter_map(|op| match op {
            Op::Text(text, ..) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_style_shows_undoes_and_new_drawings_take_the_next_one() {
    let mut c = chart();
    let id = place(
        &mut c,
        DrawingTool::Segment,
        &[(300.0, 200.0), (500.0, 150.0)],
    );
    let red = Rgba::rgb(200, 10, 20);
    let style = DrawingStyle {
        color: Some(red),
        width: Some(3.0),
        dash: Some(Dash::Dotted),
        ..DrawingStyle::default()
    };
    assert!(c.style_drawing(&id, style));
    assert!(!c.style_drawing(&id, style));
    assert!(!c.style_drawing("other", DrawingStyle::default()));
    mouse(&mut c, PointerKind::Leave, 0.0, 0.0);
    assert!(strokes(&c).contains(&(3.0, red, Dash::Dotted)));
    c.undo();
    assert!(!strokes(&c).contains(&(3.0, red, Dash::Dotted)));
    c.set_next_style(style);
    place(
        &mut c,
        DrawingTool::Segment,
        &[(300.0, 300.0), (500.0, 320.0)],
    );
    assert_eq!(c.drawings().last().unwrap().style, style);
}

#[test]
fn fills_and_labels_turn_off() {
    let mut c = chart();
    let id = place(
        &mut c,
        DrawingTool::FibonacciLine,
        &[(300.0, 300.0), (500.0, 150.0)],
    );
    let count = |c: &Chart| {
        let pieces = held(c).drawing_pieces(c, &c.frame(), &c.drawings()[0]);
        let bands = pieces
            .iter()
            .filter(|p| matches!(p, Prim::Band(..)))
            .count();
        let labels = pieces
            .iter()
            .filter(|p| matches!(p, Prim::Label(..)))
            .count();
        (bands, labels)
    };
    assert_eq!(count(&c), (6, 7));
    c.style_drawing(
        &id,
        DrawingStyle {
            fill: Some(false),
            labels: Some(false),
            ..DrawingStyle::default()
        },
    );
    assert_eq!(count(&c), (0, 0));
    // A press between the levels of a retracement goes to the chart, filled or not
    c.undo();
    edit(&mut c, |d| d.selected = None);
    click(&mut c, 600.0, 160.0);
    assert_eq!(c.selected_drawing(), None);
}

#[test]
fn a_locked_drawing_is_selected_but_neither_moves_nor_goes() {
    let mut c = chart();
    let id = place(
        &mut c,
        DrawingTool::Segment,
        &[(300.0, 200.0), (500.0, 200.0)],
    );
    assert!(c.lock_drawings(Some(&id), true));
    edit(&mut c, |d| d.selected = None);
    let before = c.drawings()[0].points.clone();
    mouse(&mut c, PointerKind::Down, 400.0, 200.0);
    mouse(&mut c, PointerKind::Move, 450.0, 260.0);
    mouse(&mut c, PointerKind::Up, 450.0, 260.0);
    assert_eq!(c.selected_drawing(), Some(id.as_str()));
    assert_eq!(c.drawings()[0].points, before);
    press(&mut c, "Delete");
    assert!(!c.delete_drawings(None));
    assert_eq!(c.drawings().len(), 1);
    assert!(c.duplicate_drawing(&id));
    assert!(!c.drawings()[1].locked, "a copy is free");
    assert!(c.delete_drawings(None));
    assert_eq!(c.drawings().len(), 1);
    assert!(c.lock_drawings(None, false));
    assert!(c.delete_drawings(Some(&id)));
    assert!(c.drawings().is_empty());
    assert_eq!(c.selected_drawing(), None);
}

#[test]
fn hidden_drawings_neither_show_nor_take_presses() {
    let mut c = chart();
    place(&mut c, DrawingTool::Rect, &[(300.0, 200.0), (500.0, 300.0)]);
    edit(&mut c, |d| d.selected = None);
    c.hide_drawings(true);
    click(&mut c, 400.0, 250.0);
    assert_eq!(c.selected_drawing(), None);
    assert!(held(&c).shown_drawings().is_empty());
    c.hide_drawings(false);
    click(&mut c, 400.0, 250.0);
    assert!(c.selected_drawing().is_some());
}

#[test]
fn a_drawing_goes_to_the_front_and_the_back() {
    let mut c = chart();
    let rect = [(300.0, 200.0), (500.0, 300.0)];
    let first = place(&mut c, DrawingTool::Rect, &rect);
    let second = place(&mut c, DrawingTool::Rect, &rect);
    assert!(c.stack_drawing(&second, false));
    assert!(!c.stack_drawing(&second, false));
    edit(&mut c, |d| d.selected = None);
    click(&mut c, 400.0, 250.0);
    assert_eq!(c.selected_drawing(), Some(first.as_str()));
    assert!(!c.stack_drawing("other", true));
}

#[test]
fn a_path_ends_on_enter_or_a_press_on_its_last_point() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Path));
    for (x, y) in [(200.0, 200.0), (300.0, 150.0), (400.0, 260.0)] {
        assert!(click(&mut c, x, y).events.is_empty());
    }
    let done = click(&mut c, 401.0, 261.0);
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(c.drawings()[0].points.len(), 3);
    c.set_tool(Some(DrawingTool::Path));
    for (x, y) in [(200.0, 300.0), (300.0, 350.0), (400.0, 360.0)] {
        click(&mut c, x, y);
    }
    press(&mut c, "Backspace");
    let done = press(&mut c, "Enter");
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(c.drawings()[1].points.len(), 2);
    // One point alone makes no path, and Escape drops it
    c.set_tool(Some(DrawingTool::Path));
    click(&mut c, 200.0, 300.0);
    press(&mut c, "Enter");
    assert_eq!(c.drawings().len(), 2);
}

#[test]
fn lines_take_a_label_and_a_note_keeps_its_text() {
    let mut c = chart();
    let line = place(
        &mut c,
        DrawingTool::Segment,
        &[(300.0, 200.0), (500.0, 200.0)],
    );
    let note = place(
        &mut c,
        DrawingTool::Callout,
        &[(300.0, 300.0), (400.0, 260.0)],
    );
    let measure = place(
        &mut c,
        DrawingTool::Measure,
        &[(300.0, 350.0), (400.0, 320.0)],
    );
    assert!(!c.set_drawing_text(&measure, "Up"), "it writes its own");
    assert!(!c.set_drawing_text(&note, "   "));
    assert!(c.set_drawing_text(&note, "Breakout"));
    assert_eq!(c.drawings()[1].text.as_deref(), Some("Breakout"));
    assert!(c.set_drawing_text(&line, "R3 1249.45"));
    assert!(texts(&c).contains(&"R3 1249.45".to_owned()));
    assert!(c.set_drawing_text(&line, " "), "a blank text takes it away");
    assert_eq!(c.drawings()[0].text, None);
}

#[test]
fn a_label_shows_on_the_chart_and_is_pressed_like_its_line() {
    let mut c = chart();
    let id = place(
        &mut c,
        DrawingTool::HorizontalStraightLine,
        &[(300.0, 200.0)],
    );
    c.set_drawing_text(&id, "Day high");
    click(&mut c, 50.0, 400.0);
    assert_eq!(c.selected_drawing(), None);
    let left = c.layout().plot.x;
    click(&mut c, left + 20.0, 190.0);
    assert_eq!(c.selected_drawing(), Some(id.as_str()));
}

#[test]
fn a_label_never_stands_under_the_legend() {
    let label_x = |c: &Chart| {
        let mut r = Recorder::default();
        c.render(&mut r);
        r.ops.iter().find_map(|op| match op {
            Op::Text(text, at, ..) if text == "R3" => Some(at.x),
            _ => None,
        })
    };
    for (width, share) in [(1000.0, 0.5), (400.0, 0.9)] {
        let mut c = chart();
        c.resize(width, 600.0);
        let top = c.layout().plot.y;
        let id = place(
            &mut c,
            DrawingTool::HorizontalStraightLine,
            &[(200.0, top + 22.0)],
        );
        c.set_drawing_text(&id, "R3");
        assert!(
            label_x(&c).unwrap() >= c.layout().plot.width * share,
            "{width}"
        );
        let mut look = c.look().clone();
        look.legend.prices = false;
        look.legend.change = false;
        look.legend.volume = false;
        look.legend.indicators = false;
        c.set_look(look);
        assert!(label_x(&c).unwrap() < 20.0, "nothing to clear at {width}");
    }
}

#[test]
fn a_host_adds_and_removes_drawings_in_single_steps() {
    let mut c = chart();
    let own = place(
        &mut c,
        DrawingTool::HorizontalStraightLine,
        &[(300.0, 200.0)],
    );
    let ask = |c: &mut Chart, doc: &str| c.edit_drawings(&Json::parse(doc).unwrap());
    let level = |id: &str, price: f64| {
        format!(
            r#"{{"id":"{id}","tool":"horizontalStraightLine","text":"{id}","points":[{{"timestamp":{OPEN},"value":{price}}}]}}"#
        )
    };
    let add = format!(
        r#"{{"add":[{},{},{}]}}"#,
        level("R1", 104.0),
        level("S1", 96.0),
        level(&own, 1.0)
    );
    let done = ask(&mut c, &add).unwrap();
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    let ids = |c: &Chart| {
        c.drawings()
            .iter()
            .map(|d| d.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&c),
        [own.as_str(), "R1", "S1"],
        "a taken id stays as it was"
    );
    assert!(texts(&c).contains(&"R1".to_owned()));
    assert!(c.undo().redraw);
    assert_eq!(
        ids(&c),
        [own.as_str()],
        "one undo takes the whole batch back"
    );
    ask(&mut c, &add).unwrap();
    ask(&mut c, r#"{"id":"S1","locked":true}"#).unwrap();
    let done = ask(&mut c, r#"{"remove":["R1","S1","gone"]}"#).unwrap();
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(ids(&c), [own.as_str(), "S1"], "a locked one stays");
    assert!(
        ask(&mut c, r#"{"remove":["R1"]}"#)
            .unwrap()
            .events
            .is_empty()
    );
    let half = format!(r#"{{"add":[{},{{"id":"x"}}]}}"#, level("R2", 105.0));
    assert_eq!(ask(&mut c, &half), None, "one bad drawing refuses them all");
    assert_eq!(c.drawings().len(), 2);
}

#[test]
fn a_host_asks_for_changes_in_one_object() {
    let mut c = chart();
    let ask = |c: &mut Chart, doc: &str| c.edit_drawings(&Json::parse(doc).unwrap());
    ask(&mut c, r##"{"next":{"color":"#0a0b0c","width":2}}"##).unwrap();
    let id = place(&mut c, DrawingTool::Text, &[(300.0, 200.0)]);
    assert_eq!(c.drawings()[0].style.width, Some(2.0));
    let doc = format!(r#"{{"id":"{id}","text":"Gap","style":{{"width":4}},"locked":true}}"#);
    let done = ask(&mut c, &doc).unwrap();
    assert!(done.events.contains(&ChartEvent::Changed(ID)));
    let d = &c.drawings()[0];
    assert_eq!(
        (d.text.as_deref(), d.style.width, d.locked),
        (Some("Gap"), Some(4.0), true)
    );
    assert!(
        ask(&mut c, &doc).unwrap().events.is_empty(),
        "nothing new to save"
    );
    assert!(ask(&mut c, r#"{"do":"delete"}"#).unwrap().events.is_empty());
    ask(&mut c, r#"{"locked":false,"hidden":true}"#).unwrap();
    assert!(held(&c).shown_drawings().is_empty());
    for action in ["duplicate", "front", "back"] {
        let doc = format!(r#"{{"id":"{id}","do":"{action}"}}"#);
        let done = ask(&mut c, &doc).unwrap();
        assert!(done.events.contains(&ChartEvent::Changed(ID)), "{action}");
    }
    for bad in [r#"{"do":"burn"}"#, r#"{"id":3}"#, r#"{"next":{"width":0}}"#] {
        assert_eq!(ask(&mut c, bad), None, "{bad}");
    }
    ask(&mut c, r#"{"do":"delete"}"#).unwrap();
    assert!(c.drawings().is_empty());
}
