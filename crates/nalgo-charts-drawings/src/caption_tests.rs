use super::*;
use nalgo_charts_core::locale::Locale;
use nalgo_charts_core::paint::Point;

const PLOT: Rect = Rect::new(0.0, 0.0, 800.0, 400.0);

fn label(tool: DrawingTool, text: &str, pixels: &[(f64, f64)]) -> Option<(Point, Align)> {
    let pixels: Vec<Point> = pixels.iter().map(|(x, y)| Point::new(*x, *y)).collect();
    let values = vec![100.0; pixels.len()];
    let sketch = Sketch {
        tool,
        text: Some(text),
        pixels: &pixels,
        values: &values,
        bars: 1,
        span_ms: 60_000,
        trail: &[],
        plot: PLOT,
        decimals: 2,
        locale: &Locale::default(),
    };
    let mut out = Vec::new();
    caption(&mut out, &sketch);
    match out.pop() {
        Some(Prim::Note(_, at, align)) => Some((at, align)),
        _ => None,
    }
}

#[test]
fn a_level_is_labelled_above_its_left_end() {
    let (at, align) = label(DrawingTool::HorizontalStraightLine, "R3", &[(300.0, 200.0)]).unwrap();
    assert_eq!((at, align), (Point::new(6.0, 196.0), Align::Left));
    let ray = |to: f64| {
        let points = [(300.0, 200.0), (to, 200.0)];
        label(DrawingTool::HorizontalRayLine, "R3", &points)
            .unwrap()
            .0
    };
    assert_eq!((ray(500.0).x, ray(100.0).x), (300.0, 6.0));
}

#[test]
fn an_endless_line_is_labelled_where_it_was_drawn() {
    let points = [(100.0, 300.0), (300.0, 250.0)];
    for tool in [DrawingTool::RayLine, DrawingTool::StraightLine] {
        let at = label(tool, "t", &points);
        assert_eq!(
            at,
            Some((Point::new(300.0, 246.0), Align::Right)),
            "{tool:?}"
        );
    }
    let left = [(-300.0, 200.0), (-100.0, 190.0)];
    let (at, _) = label(DrawingTool::RayLine, "t", &left).unwrap();
    assert!(
        PLOT.contains(at),
        "the points are off screen, the line is not"
    );
    assert_eq!(label(DrawingTool::Segment, "t", &left), None);
}

#[test]
fn the_label_of_a_retracement_clears_its_levels() {
    let fib = |top: f64| {
        label(
            DrawingTool::FibonacciLine,
            "t",
            &[(100.0, 300.0), (300.0, top)],
        )
    };
    assert_eq!(fib(100.0), Some((Point::new(100.0, 78.0), Align::Left)));
    assert_eq!(fib(20.0), Some((Point::new(794.0, 18.0), Align::Right)));
}

#[test]
fn a_slanted_line_runs_away_under_its_label() {
    let up = label(DrawingTool::Segment, "t", &[(100.0, 300.0), (500.0, 100.0)]);
    assert_eq!(up, Some((Point::new(500.0, 96.0), Align::Right)));
    let down = label(DrawingTool::Segment, "t", &[(100.0, 100.0), (500.0, 300.0)]);
    assert_eq!(down, Some((Point::new(100.0, 96.0), Align::Left)));
}

#[test]
fn a_label_follows_the_part_of_the_line_on_screen() {
    let (at, align) = label(
        DrawingTool::Segment,
        "t",
        &[(-400.0, 200.0), (1200.0, 200.0)],
    )
    .unwrap();
    assert_eq!((at, align), (Point::new(6.0, 196.0), Align::Left));
    let gone = label(
        DrawingTool::Segment,
        "t",
        &[(900.0, 200.0), (1200.0, 200.0)],
    );
    assert_eq!(gone, None);
    let (at, _) = label(DrawingTool::Segment, "t", &[(100.0, 2.0), (500.0, 2.0)]).unwrap();
    assert!(at.y >= ROOM_PX, "never cut by the top edge");
}

#[test]
fn shapes_are_labelled_at_their_top_left() {
    let tools = [
        DrawingTool::Rect,
        DrawingTool::Ellipse,
        DrawingTool::Triangle,
    ];
    for tool in tools {
        let at = label(tool, "Supply", &[(500.0, 300.0), (200.0, 100.0)]);
        assert_eq!(at, Some((Point::new(200.0, 96.0), Align::Left)));
    }
}

#[test]
fn every_label_tool_places_one_and_the_others_none() {
    let points = [(300.0, 200.0), (500.0, 150.0), (420.0, 260.0)];
    for tool in DrawingTool::ALL {
        let placed = label(tool, "Gap", &points);
        assert_eq!(placed.is_some(), tool.takes_label(), "{tool:?}");
        assert_eq!(label(tool, "", &points), None);
        assert!(!(tool.has_text() && tool.takes_label()), "{tool:?}");
    }
}
