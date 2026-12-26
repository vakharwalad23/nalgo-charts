use super::*;
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{ChartEvent, Layer, PointerKind, PointerType};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Op, Recorder, Rgba};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;
const RED: Rgba = Rgba::rgb(0xff, 0, 0);

fn chart() -> Chart {
    let bar = |i: i64| Bar {
        time: OPEN + i * MIN,
        open: 100.0,
        high: 104.0,
        low: 96.0,
        close: 101.0,
        volume: 10.0,
    };
    let mut c = Chart::new("1m", MIN).with(Shapes::default());
    c.resize(800.0, 500.0);
    c.load((0..300).map(bar).collect(), true);
    c
}

fn shape(text: &str) -> Option<Shape> {
    Shape::from_json(&Json::parse(text)?)
}

// A red box over bars 250 to 270, from 98 to 102
fn block(more: &str) -> Shape {
    let (from, to) = (OPEN + 250 * MIN, OPEN + 270 * MIN);
    shape(&format!(
        r##"{{"id":"b","kind":"rect","fill":"#ff0000","points":[{{"time":{from},"price":102}},{{"time":{to},"price":98}}]{more}}}"##
    ))
    .unwrap()
}

fn on(c: &Chart, i: i64, price: f64) -> Point {
    Anchor::at(OPEN + i * MIN, price).pixel(c, &c.frame())
}

fn act(c: &mut Chart, kind: PointerKind, at: Point) -> Vec<String> {
    let r = c.pointer(Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at,
    });
    let mut all = c.take_events();
    all.extend(r.events);
    all.iter().filter_map(told).collect()
}

fn told(e: &ChartEvent) -> Option<String> {
    let ChartEvent::Plugin(e) = e else {
        return None;
    };
    Some(format!("{} {} {}", e.plugin(), e.name(), e.data()))
}

fn painted(c: &Chart, layer: Layer) -> Vec<Op> {
    let mut p = Recorder::default();
    c.render_layer(&mut p, layer);
    p.ops
}

fn reds(c: &Chart, layer: Layer) -> usize {
    let red = |op: &&Op| matches!(op, Op::Rect(_, color) if *color == RED);
    painted(c, layer).iter().filter(red).count()
}

#[test]
fn shapes_read_with_their_defaults_and_refuse_what_does_not_read() {
    let s = block("");
    assert_eq!(
        (s.width, s.drag, s.hit, s.below),
        (1.0, Drag::No, true, false)
    );
    assert_eq!(s.points[0], Anchor::at(OPEN + 250 * MIN, 102.0));
    let line = |points: &str, more: &str| {
        shape(&format!(
            r#"{{"id":"a","kind":"line","points":{points}{more}}}"#
        ))
    };
    let two = r#"[{"x":0,"price":1},{"x":1,"y":0.5,"dy":-4}]"#;
    let read = line(two, "").unwrap();
    assert_eq!(read.points[1].y, Up::Share(0.5));
    let back: Vec<String> = read
        .points
        .iter()
        .map(|a| Json::from(a).to_string())
        .collect();
    assert_eq!(back, [r#"{"x":0,"price":1}"#, r#"{"x":1,"y":0.5,"dy":-4}"#]);
    assert!(line("[]", "").is_none(), "too few points");
    assert!(line(r#"[{"x":0},{"x":1}]"#, "").is_none(), "no height");
    for wrong in [
        r#","color":"blue-ish""#,
        r#","drag":"up""#,
        r#","width":"2""#,
    ] {
        assert!(line(two, wrong).is_none(), "{wrong}");
    }
    assert!(shape(r#"{"id":"","kind":"line","points":[]}"#).is_none());
    assert!(shape(r#"{"id":"a","kind":"star","points":[]}"#).is_none());
}

#[test]
fn a_shape_moves_with_the_bars_and_a_share_stays() {
    let mut c = chart();
    assert!(c.put_shape(block("")));
    let label = r#"{"id":"n","kind":"label","text":"Paused","points":[{"x":0.5,"y":0.1}]}"#;
    assert!(c.put_shape(shape(label).unwrap()));
    let places = |c: &Chart| {
        let mut at = (0.0, 0.0);
        for op in painted(c, Layer::Overlay) {
            match op {
                Op::Rect(r, color) if color == RED => at.0 = r.x,
                Op::Text(t, p, _) if t == "Paused" => at.1 = p.x,
                _ => {}
            }
        }
        at
    };
    let before = places(&c);
    act(&mut c, PointerKind::Down, Point::new(300.0, 460.0));
    act(&mut c, PointerKind::Move, Point::new(420.0, 460.0));
    let after = places(&c);
    assert!(after.0 > before.0 + 100.0, "{before:?} {after:?}");
    assert_eq!(after.1, before.1);
}

#[test]
fn a_shape_is_drawn_in_one_layer_and_only_where_it_shows() {
    let mut c = chart();
    c.put_shape(block(""));
    let each = [Layer::Base, Layer::Live, Layer::Overlay, Layer::Top];
    assert_eq!(each.map(|l| reds(&c, l)), [0, 0, 1, 0]);
    c.put_shape(block(r#","below":true"#));
    assert_eq!(each.map(|l| reds(&c, l)), [1, 0, 0, 0]);
    assert_eq!(c.shapes().len(), 1, "the same id is the same shape");
    let mut far = block("");
    far.points = vec![Anchor::at(OPEN, 102.0), Anchor::at(OPEN + MIN, 98.0)];
    c.put_shape(far);
    assert_eq!(reds(&c, Layer::Full), 0);
}

#[test]
fn hover_and_click_are_told_by_id() {
    let mut c = chart();
    c.put_shape(block(""));
    let at = on(&c, 260, 100.0);
    assert_eq!(
        act(&mut c, PointerKind::Move, at),
        [r#"shapes hover {"id":"b"}"#]
    );
    assert_eq!(c.cursor(), Cursor::Press);
    let near = Point::new(at.x + 2.0, at.y);
    assert!(
        act(&mut c, PointerKind::Move, near).is_empty(),
        "still over it"
    );
    let pressed = act(&mut c, PointerKind::Down, at);
    let time = OPEN + 260 * MIN;
    assert_eq!(pressed.len(), 1);
    let start = format!(r#"shapes press {{"id":"b","time":{time},"price":"#);
    assert!(pressed[0].starts_with(&start), "{pressed:?}");
    let released = act(&mut c, PointerKind::Up, at);
    assert!(released[0].starts_with("shapes click"), "{released:?}");
    let away = on(&c, 285, 100.0);
    assert_eq!(
        act(&mut c, PointerKind::Move, away),
        [r#"shapes hover {"id":null}"#]
    );
    c.put_shape(block(r#","hit":false"#));
    assert!(act(&mut c, PointerKind::Move, at).is_empty());
}

#[test]
fn a_shape_that_stays_put_lets_the_chart_pan() {
    let mut c = chart();
    c.put_shape(block(""));
    let at = on(&c, 260, 100.0);
    let left = |c: &Chart| c.index_at(&c.frame(), 0.0);
    let (kept, view) = (c.shapes()[0].clone(), left(&c));
    act(&mut c, PointerKind::Move, at);
    act(&mut c, PointerKind::Down, at);
    assert!(!c.holding());
    act(&mut c, PointerKind::Move, Point::new(at.x + 90.0, at.y));
    let told = act(&mut c, PointerKind::Up, Point::new(at.x + 90.0, at.y));
    assert!(told.is_empty(), "{told:?}");
    assert!(left(&c) < view - 5.0);
    assert_eq!(c.shapes()[0], kept);
}

#[test]
fn a_drag_moves_a_shape_by_whole_bars_and_reports_each_step() {
    let mut c = chart();
    c.put_shape(block(r#","drag":"both""#));
    let at = on(&c, 260, 100.0);
    let space = c.view().bar_space();
    act(&mut c, PointerKind::Move, at);
    act(&mut c, PointerKind::Down, at);
    assert!(c.holding());
    // A press leaves its slop first, so the shape follows from there
    act(&mut c, PointerKind::Move, Point::new(at.x + 3.5, at.y));
    let to = Point::new(at.x + 3.0 + 5.0 * space, at.y);
    let told = act(&mut c, PointerKind::Move, to);
    assert!(
        told[0].starts_with(r#"shapes drag {"id":"b","points":[{"time":"#),
        "{told:?}"
    );
    let expected = [
        Anchor::at(OPEN + 255 * MIN, 102.0),
        Anchor::at(OPEN + 275 * MIN, 98.0),
    ];
    assert_eq!(c.shapes()[0].points, expected);
    let dropped = act(&mut c, PointerKind::Up, to);
    assert!(dropped[0].starts_with("shapes drop"), "{dropped:?}");
    assert_eq!(c.shapes()[0].points, expected);
}

#[test]
fn a_shape_dragged_one_way_keeps_the_other() {
    let mut c = chart();
    let level = r#"{"id":"l","kind":"line","drag":"price","points":[{"x":0,"price":99},{"x":1,"price":99}]}"#;
    c.put_shape(shape(level).unwrap());
    let at = on(&c, 260, 99.0);
    act(&mut c, PointerKind::Move, at);
    assert_eq!(c.cursor(), Cursor::Rows);
    act(&mut c, PointerKind::Down, at);
    act(
        &mut c,
        PointerKind::Move,
        Point::new(at.x + 60.0, at.y - 40.0),
    );
    let points = &c.shapes()[0].points;
    assert_eq!(
        (points[0].x, points[1].x),
        (Across::Share(0.0), Across::Share(1.0))
    );
    let price = |a: &Anchor| match a.y {
        Up::Price(price) => price,
        Up::Share(_) => f64::NAN,
    };
    assert!(price(&points[0]) > 99.5);
    assert_eq!(price(&points[0]), price(&points[1]));
}

#[test]
fn a_second_finger_or_a_cancel_puts_a_dragged_shape_back() {
    let mut c = chart();
    let still = block(r#","drag":"both""#);
    c.put_shape(still.clone());
    let at = on(&c, 260, 100.0);
    let to = Point::new(at.x + 70.0, at.y + 20.0);
    act(&mut c, PointerKind::Down, at);
    act(&mut c, PointerKind::Move, to);
    assert_ne!(c.shapes()[0], still);
    let second = Pointer {
        kind: PointerKind::Down,
        id: 2,
        device: PointerType::Touch,
        at: Point::new(100.0, 100.0),
    };
    c.pointer(second);
    let events: Vec<String> = c.take_events().iter().filter_map(told).collect();
    assert!(events[0].starts_with("shapes drop"), "{events:?}");
    assert_eq!(c.shapes()[0], still);
    for id in [2, 1] {
        c.pointer(Pointer {
            kind: PointerKind::Up,
            id,
            ..second
        });
    }
    act(&mut c, PointerKind::Down, at);
    act(&mut c, PointerKind::Move, to);
    act(&mut c, PointerKind::Cancel, to);
    assert_eq!(c.shapes()[0], still);
}

#[test]
fn the_shape_on_top_is_found_first() {
    let mut c = chart();
    let named = |id: &str, more: &str| Shape {
        id: id.into(),
        ..block(more)
    };
    c.set_shapes(vec![
        named("low", ""),
        named("top", ""),
        named("under", r#","below":true"#),
    ]);
    let at = on(&c, 260, 100.0);
    let over = |c: &mut Chart| {
        act(c, PointerKind::Leave, at);
        act(c, PointerKind::Move, at)
    };
    assert_eq!(over(&mut c), [r#"shapes hover {"id":"top"}"#]);
    for (gone, next) in [("top", "low"), ("low", "under")] {
        assert!(c.remove_shape(gone));
        assert!(!c.remove_shape(gone));
        let told = over(&mut c);
        assert_eq!(
            told.last().unwrap(),
            &format!(r#"shapes hover {{"id":"{next}"}}"#)
        );
    }
}

#[test]
fn circles_areas_and_labels_are_found_by_what_they_cover() {
    let mut c = chart();
    let time = OPEN + 260 * MIN;
    let round = format!(
        r#"{{"id":"c","kind":"circle","radius":20,"points":[{{"time":{time},"price":100}}]}}"#
    );
    let area = r##"{"id":"a","kind":"area","fill":"#00ff0040","points":[{"x":0.1,"y":0.1},{"x":0.3,"y":0.1},{"x":0.1,"y":0.4}]}"##;
    let label = r##"{"id":"l","kind":"label","text":"Note","align":"right","fill":"#000000","points":[{"x":0.9,"y":0.2}]}"##;
    for text in [round.as_str(), area, label] {
        assert!(c.put_shape(shape(text).unwrap()));
    }
    let frame = c.frame();
    let plot = frame.layout.plot;
    let share = |x: f64, y: f64| Point::new(plot.width * x, plot.height * y);
    let center = on(&c, 260, 100.0);
    let held = c.plugin::<Shapes>().unwrap();
    let found = |at| {
        held.shape_at(&c, &frame, at, PointerType::Mouse)
            .map(|s| s.id.as_str())
    };
    assert_eq!(found(Point::new(center.x + 19.0, center.y)), Some("c"));
    assert_eq!(found(Point::new(center.x + 18.0, center.y + 18.0)), None);
    assert_eq!(found(share(0.15, 0.15)), Some("a"));
    assert_eq!(found(share(0.28, 0.38)), None);
    let end = share(0.9, 0.2);
    assert_eq!(found(Point::new(end.x - 10.0, end.y)), Some("l"));
    assert_eq!(found(Point::new(end.x + 10.0, end.y)), None);
}

#[test]
fn a_chart_without_the_plugin_takes_no_shape() {
    let mut c = Chart::new("1m", MIN);
    assert!(!c.put_shape(block("")) && !c.remove_shape("b"));
    c.set_shapes(vec![block("")]);
    assert!(c.shapes().is_empty());
}
