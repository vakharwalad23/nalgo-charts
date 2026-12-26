use super::*;
use nalgo_charts_core::locale::Locale;

const PLOT: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

fn first_line(pieces: &[Prim]) -> (Point, Point) {
    pieces
        .iter()
        .find_map(|p| match p {
            Prim::Line(a, b) => Some((*a, *b)),
            _ => None,
        })
        .unwrap()
}

fn draw(tool: DrawingTool, pixels: &[Point]) -> Vec<Prim> {
    prims(&Sketch {
        tool,
        text: Some("Gap"),
        pixels,
        values: &[100.0, 110.0, 105.0],
        bars: 5,
        span_ms: 0,
        trail: &[],
        plot: PLOT,
        decimals: 2,
        locale: &Locale::default(),
    })
}

#[test]
fn measure_labels_match_the_web_tool() {
    assert_eq!(
        measure_label(&Locale::default(), 100.0, 112.3, 14, 2),
        "+12.30 (+12.30%), 14 bars"
    );
    assert_eq!(
        measure_label(&Locale::default(), 100.0, 90.0, -1, 1),
        "-10.0 (-10.00%), 1 bar"
    );
    assert_eq!(
        measure_label(&Locale::default(), 0.0, 0.0, 0, 0),
        "0 (0.00%), 0 bars"
    );
}

#[test]
fn extended_lines_reach_the_plot_edges() {
    let pieces = draw(
        DrawingTool::StraightLine,
        &[Point::new(100.0, 100.0), Point::new(200.0, 150.0)],
    );
    let (a, b) = first_line(&pieces);
    assert!((a.x - 0.0).abs() < 1e-9 && (a.y - 50.0).abs() < 1e-9);
    assert!((b.x - 400.0).abs() < 1e-9 && (b.y - 250.0).abs() < 1e-9);
    let ray = draw(
        DrawingTool::RayLine,
        &[Point::new(100.0, 100.0), Point::new(200.0, 150.0)],
    );
    let (a, _) = first_line(&ray);
    assert!((a.x - 100.0).abs() < 1e-9);
}

#[test]
fn horizontal_and_vertical_lines_span_the_plot() {
    let h = draw(
        DrawingTool::HorizontalStraightLine,
        &[Point::new(50.0, 80.0)],
    );
    assert_eq!(
        first_line(&h),
        (Point::new(0.0, 80.0), Point::new(400.0, 80.0))
    );
    let v = draw(DrawingTool::VerticalStraightLine, &[Point::new(50.0, 80.0)]);
    assert_eq!(
        first_line(&v),
        (Point::new(50.0, 0.0), Point::new(50.0, 300.0))
    );
    let ray = draw(
        DrawingTool::HorizontalRayLine,
        &[Point::new(50.0, 80.0), Point::new(10.0, 90.0)],
    );
    assert_eq!(
        first_line(&ray),
        (Point::new(50.0, 80.0), Point::new(0.0, 80.0))
    );
}

#[test]
fn channels_draw_their_parallels() {
    let pts = [
        Point::new(100.0, 100.0),
        Point::new(200.0, 100.0),
        Point::new(150.0, 140.0),
    ];
    let lines = |pieces: &[Prim]| {
        pieces
            .iter()
            .filter(|p| matches!(p, Prim::Line(..)))
            .count()
    };
    let parallel = draw(DrawingTool::ParallelStraightLine, &pts);
    assert_eq!(lines(&parallel), 2);
    assert!(hit(&parallel, Point::new(300.0, 140.0), 2.0, 11.0));
    let channel = draw(DrawingTool::PriceChannelLine, &pts);
    assert_eq!(lines(&channel), 3);
    assert!(hit(&channel, Point::new(300.0, 60.0), 2.0, 11.0));
    assert_eq!(lines(&draw(DrawingTool::PriceChannelLine, &pts[..2])), 1);
}

#[test]
fn fibonacci_levels_are_labelled_with_prices() {
    let pieces = draw(
        DrawingTool::FibonacciLine,
        &[Point::new(100.0, 200.0), Point::new(200.0, 100.0)],
    );
    let texts: Vec<&str> = pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Label(t, ..) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), FIB_LEVELS.len());
    assert_eq!(texts[0], "0 (110.00)");
    assert_eq!(texts[6], "1 (100.00)");
}

#[test]
fn presses_hit_lines_fills_and_labels() {
    let rect = draw(
        DrawingTool::Rect,
        &[Point::new(100.0, 100.0), Point::new(200.0, 200.0)],
    );
    assert!(hit(&rect, Point::new(150.0, 150.0), 4.0, 11.0));
    assert!(!hit(&rect, Point::new(250.0, 150.0), 4.0, 11.0));
    let seg = draw(
        DrawingTool::Segment,
        &[Point::new(0.0, 0.0), Point::new(100.0, 0.0)],
    );
    assert!(hit(&seg, Point::new(50.0, 3.0), 4.0, 11.0));
    assert!(!hit(&seg, Point::new(150.0, 0.0), 4.0, 11.0));
    let note = draw(DrawingTool::Text, &[Point::new(10.0, 50.0)]);
    assert!(hit(&note, Point::new(15.0, 45.0), 4.0, 11.0));
    assert!(draw(DrawingTool::Segment, &[]).is_empty());
}

#[test]
fn segments_measure_distance_to_their_ends() {
    let d = distance_to_segment(
        Point::new(13.0, 4.0),
        Point::new(0.0, 0.0),
        Point::new(10.0, 0.0),
    );
    assert!((d - 5.0).abs() < 1e-9);
}
