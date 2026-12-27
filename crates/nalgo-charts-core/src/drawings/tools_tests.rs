use super::super::{DrawingTool, Sketch, prims};
use super::*;

const PLOT: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

fn draw(tool: DrawingTool, pixels: &[Point], values: &[f64]) -> Vec<Prim> {
    prims(&Sketch {
        tool,
        text: None,
        pixels,
        values,
        bars: 5,
        span_ms: 0,
        trail: &[],
        plot: PLOT,
        decimals: 2,
    })
}

fn zones(pieces: &[Prim]) -> Vec<(Vec<Point>, bool)> {
    pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Zone(points, up) => Some((points.clone(), *up)),
            _ => None,
        })
        .collect()
}

fn texts(pieces: &[Prim]) -> Vec<String> {
    pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Label(text, ..) | Prim::Pill(text, ..) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn lines(pieces: &[Prim]) -> Vec<(Point, Point)> {
    pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Line(a, b) | Prim::Level(a, b, _) => Some((*a, *b)),
            _ => None,
        })
        .collect()
}

fn span(points: &[Point]) -> (f64, f64) {
    let ys = points.iter().map(|p| p.y);
    (
        ys.clone().fold(f64::INFINITY, f64::min),
        ys.fold(f64::NEG_INFINITY, f64::max),
    )
}

#[test]
fn a_long_position_shows_target_and_stop_zones_with_the_ratio() {
    let pixels = [
        Point::new(100.0, 150.0),
        Point::new(200.0, 100.0),
        Point::new(200.0, 175.0),
    ];
    let pieces = draw(
        DrawingTool::NalgoLongPosition,
        &pixels,
        &[100.0, 110.0, 95.0],
    );
    let zones = zones(&pieces);
    assert_eq!(zones.len(), 2);
    let (target, up) = &zones[0];
    assert!(*up);
    assert_eq!(span(target), (100.0, 150.0));
    let (stop, up) = &zones[1];
    assert!(!*up);
    assert_eq!(span(stop), (150.0, 175.0));
    let labels = texts(&pieces);
    assert!(labels.contains(&"Target 110.00 (+10.00%)".to_owned()));
    assert!(labels.contains(&"Stop 95.00 (-5.00%)".to_owned()));
    assert!(labels.contains(&"R:R 2.00".to_owned()));
}

#[test]
fn a_position_without_risk_shows_no_ratio() {
    let pixels = [
        Point::new(100.0, 150.0),
        Point::new(200.0, 100.0),
        Point::new(200.0, 150.0),
    ];
    let pieces = draw(
        DrawingTool::NalgoShortPosition,
        &pixels,
        &[100.0, 90.0, 100.0],
    );
    assert!(texts(&pieces).contains(&"R:R -".to_owned()));
}

#[test]
fn a_position_draft_mirrors_the_stop_on_the_side_its_tool_names() {
    let pixels = [Point::new(100.0, 150.0), Point::new(200.0, 120.0)];
    let long = draw(DrawingTool::NalgoLongPosition, &pixels, &[100.0, 106.0]);
    let zones_long = zones(&long);
    assert_eq!(span(&zones_long[0].0), (120.0, 150.0));
    assert_eq!(span(&zones_long[1].0), (150.0, 180.0));
    assert!(texts(&long).contains(&"Stop 94.00 (-6.00%)".to_owned()));
    let short = draw(DrawingTool::NalgoShortPosition, &pixels, &[100.0, 106.0]);
    let zones_short = zones(&short);
    assert_eq!(span(&zones_short[0].0), (150.0, 180.0));
    assert_eq!(span(&zones_short[1].0), (120.0, 150.0));
    assert!(texts(&short).contains(&"Target 94.00 (-6.00%)".to_owned()));
}

#[test]
fn an_arrow_has_a_head_at_its_second_point() {
    let a = Point::new(100.0, 100.0);
    let b = Point::new(200.0, 100.0);
    let pieces = draw(DrawingTool::NalgoArrow, &[a, b], &[100.0, 100.0]);
    let lines = lines(&pieces);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], (a, b));
    for (from, tip) in &lines[1..] {
        assert_eq!(*from, b);
        assert!(tip.x < b.x);
        let length = ((tip.x - b.x).powi(2) + (tip.y - b.y).powi(2)).sqrt();
        assert!((length - ARROW_HEAD_PX).abs() < 1e-9);
    }
    assert!((lines[1].1.y - b.y) * (lines[2].1.y - b.y) < 0.0);
}

#[test]
fn a_zero_length_arrow_draws_no_head() {
    let a = Point::new(100.0, 100.0);
    let pieces = draw(DrawingTool::NalgoArrow, &[a, a], &[100.0, 100.0]);
    assert_eq!(lines(&pieces).len(), 1);
}

#[test]
fn fibonacci_extension_levels_add_the_first_leg_to_the_third_point() {
    let pixels = [
        Point::new(50.0, 200.0),
        Point::new(100.0, 100.0),
        Point::new(150.0, 150.0),
    ];
    let pieces = draw(
        DrawingTool::FibonacciExtension,
        &pixels,
        &[100.0, 120.0, 110.0],
    );
    let labels = texts(&pieces);
    assert_eq!(labels.len(), FIB_EXTENSION_LEVELS.len());
    assert!(labels.contains(&"1 (130.00)".to_owned()));
    assert!(labels.contains(&"1.618 (142.36)".to_owned()));
    let level_one = lines(&pieces)
        .into_iter()
        .find(|(a, b)| a.x == 150.0 && (a.y - 50.0).abs() < 1e-9 && b.y == a.y)
        .unwrap();
    assert_eq!(level_one.1.x, PLOT.right());
}

#[test]
fn a_fibonacci_extension_draft_draws_the_first_leg() {
    let pixels = [Point::new(50.0, 200.0), Point::new(100.0, 100.0)];
    let pieces = draw(DrawingTool::FibonacciExtension, &pixels, &[100.0, 120.0]);
    assert_eq!(lines(&pieces), vec![(pixels[0], pixels[1])]);
    assert!(texts(&pieces).is_empty());
}

#[test]
fn a_pitchfork_runs_its_median_through_the_middle_of_the_last_two_points() {
    let pixels = [
        Point::new(50.0, 150.0),
        Point::new(150.0, 100.0),
        Point::new(150.0, 200.0),
    ];
    let pieces = draw(
        DrawingTool::AndrewsPitchfork,
        &pixels,
        &[100.0, 110.0, 90.0],
    );
    let lines = lines(&pieces);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0].0, pixels[0]);
    assert!((lines[0].1.x - PLOT.right()).abs() < 1e-9);
    assert!((lines[0].1.y - 150.0).abs() < 1e-9);
    assert!((lines[1].1.y - 100.0).abs() < 1e-9);
    assert!((lines[2].1.y - 200.0).abs() < 1e-9);
    assert_eq!(lines[3], (pixels[1], pixels[2]));
}

#[test]
fn a_pitchfork_draft_draws_its_first_line() {
    let pixels = [Point::new(50.0, 150.0), Point::new(150.0, 100.0)];
    let pieces = draw(DrawingTool::AndrewsPitchfork, &pixels, &[100.0, 110.0]);
    assert_eq!(lines(&pieces), vec![(pixels[0], pixels[1])]);
}

#[test]
fn a_press_inside_a_zone_hits_the_position() {
    let pixels = [
        Point::new(100.0, 150.0),
        Point::new(200.0, 100.0),
        Point::new(200.0, 175.0),
    ];
    let pieces = draw(
        DrawingTool::NalgoLongPosition,
        &pixels,
        &[100.0, 110.0, 95.0],
    );
    assert!(super::super::hit(
        &pieces,
        Point::new(150.0, 125.0),
        4.0,
        11.0
    ));
    assert!(super::super::hit(
        &pieces,
        Point::new(150.0, 170.0),
        4.0,
        11.0
    ));
    assert!(!super::super::hit(
        &pieces,
        Point::new(300.0, 125.0),
        4.0,
        11.0
    ));
}
