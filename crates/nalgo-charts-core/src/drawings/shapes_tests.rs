use super::super::{DrawingTool, MAX_PATH_POINTS, hit, prims};
use super::*;
use crate::paint::Rect;

const A: Point = Point::new(100.0, 200.0);
const B: Point = Point::new(200.0, 100.0);

fn sketch(tool: DrawingTool, pixels: &[Point]) -> Vec<Prim> {
    prims(&Sketch {
        tool,
        text: Some("Breakout"),
        pixels,
        values: &[100.0, 110.0, 105.0],
        bars: -14,
        span_ms: 135 * 60_000,
        trail: &[],
        plot: Rect::new(0.0, 0.0, 400.0, 300.0),
        decimals: 2,
    })
}

fn labels(pieces: &[Prim]) -> Vec<&str> {
    pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Label(t, ..) | Prim::Pill(t, ..) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_ellipse_fills_its_box_and_takes_presses_inside() {
    let pieces = sketch(DrawingTool::NalgoEllipse, &[A, B]);
    let Some(Prim::Path(points)) = pieces.iter().find(|p| matches!(p, Prim::Path(_))) else {
        panic!("no outline");
    };
    assert_eq!(points.len(), ELLIPSE_CORNERS + 1);
    for p in points {
        let off = ((p.x - 150.0) / 50.0).powi(2) + ((p.y - 150.0) / 50.0).powi(2);
        assert!((off - 1.0).abs() < 1e-9, "{off}");
    }
    assert!(hit(&pieces, Point::new(150.0, 150.0), 4.0, 11.0));
    assert!(!hit(&pieces, Point::new(108.0, 108.0), 4.0, 11.0));
}

#[test]
fn a_triangle_closes_once_it_has_three_points() {
    let c = Point::new(180.0, 220.0);
    let count = |pixels: &[Point]| {
        let pieces = sketch(DrawingTool::NalgoTriangle, pixels);
        pieces
            .iter()
            .filter(|p| matches!(p, Prim::Line(..)))
            .count()
    };
    assert_eq!((count(&[A, B]), count(&[A, B, c])), (1, 3));
}

#[test]
fn a_path_ends_in_an_arrow_head() {
    let c = Point::new(300.0, 100.0);
    let pieces = sketch(DrawingTool::NalgoPath, &[A, B, c]);
    assert_eq!(pieces.first(), Some(&Prim::Path(vec![A, B, c])));
    let heads = pieces
        .iter()
        .filter(|p| matches!(p, Prim::Line(from, _) if *from == c));
    assert_eq!(heads.count(), 2);
    assert_eq!(DrawingTool::NalgoPath.point_range(), (2, MAX_PATH_POINTS));
}

#[test]
fn arrow_marks_stand_outside_the_bar_they_point_at() {
    for (tool, ink, side) in [
        (DrawingTool::NalgoArrowUp, Ink::Up, 1.0),
        (DrawingTool::NalgoArrowDown, Ink::Down, -1.0),
    ] {
        let pieces = sketch(tool, &[A]);
        let [Prim::Mark(corners, found)] = pieces.as_slice() else {
            panic!("{pieces:?}");
        };
        assert_eq!(*found, ink);
        assert!(corners.iter().all(|p| (p.y - A.y) * side >= 4.0));
    }
}

#[test]
fn ranges_say_what_they_measure() {
    let price = sketch(DrawingTool::NalgoPriceRange, &[A, B]);
    assert_eq!(labels(&price), ["+10.00 (+10.00%)"]);
    let date = sketch(DrawingTool::NalgoDateRange, &[A, B]);
    assert_eq!(labels(&date), ["14 bars, 2h 15m"]);
    let both = sketch(DrawingTool::NalgoMeasure, &[A, B]);
    assert_eq!(labels(&both), ["+10.00 (+10.00%), 14 bars"]);
}

#[test]
fn a_length_of_time_shows_its_two_largest_units() {
    let minute = 60_000;
    for (minutes, text) in [
        (0, "0m"),
        (45, "45m"),
        (120, "2h"),
        (-135, "2h 15m"),
        (1_440, "1d"),
        (3 * 1_440 + 250, "3d 4h"),
    ] {
        assert_eq!(span(minutes * minute), text);
    }
}

#[test]
fn a_callout_is_taken_by_its_box() {
    let pieces = sketch(DrawingTool::NalgoCallout, &[A, B]);
    assert_eq!(labels(&pieces), ["Breakout"]);
    assert!(hit(&pieces, Point::new(220.0, 104.0), 0.0, 11.0));
}

#[test]
fn a_gann_fan_runs_its_middle_line_through_the_second_point() {
    let pieces = sketch(DrawingTool::NalgoGannFan, &[A, B]);
    assert_eq!(labels(&pieces).len(), 9);
    let rays: Vec<(Point, Point)> = pieces
        .iter()
        .filter_map(|p| match p {
            Prim::Level(a, b, _) => Some((*a, *b)),
            _ => None,
        })
        .collect();
    assert_eq!(rays.len(), 9);
    let (from, to) = rays[4];
    assert_eq!(from, A);
    assert!(((to.y - A.y) / (to.x - A.x) + 1.0).abs() < 1e-9);
    // The tint never takes a press meant for the bars under it
    assert!(!hit(&pieces, Point::new(300.0, 160.0), 2.0, 11.0));
    assert_eq!(sketch(DrawingTool::NalgoGannFan, &[A, A]).len(), 1);
}

#[test]
fn a_gann_box_has_seven_levels_each_way() {
    let pieces = sketch(DrawingTool::NalgoGannBox, &[A, B]);
    let lines = pieces.iter().filter(|p| matches!(p, Prim::Level(..)));
    assert_eq!(lines.count(), 14);
    assert_eq!(labels(&pieces)[2..4], ["0.25", "0.25"]);
}

#[test]
fn elliott_waves_name_their_turns_outside_them() {
    let points = [A, B, Point::new(230.0, 150.0), Point::new(300.0, 40.0)];
    for (tool, names) in [
        (DrawingTool::NalgoElliottCorrection, ["0", "A", "B", "C"]),
        (DrawingTool::NalgoElliottDoubleCombo, ["0", "W", "X", "Y"]),
        (DrawingTool::NalgoElliottImpulse, ["0", "1", "2", "3"]),
        (DrawingTool::NalgoElliottTriangle, ["0", "A", "B", "C"]),
        (DrawingTool::NalgoElliottTripleCombo, ["0", "W", "X", "Y"]),
    ] {
        let pieces = sketch(tool, &points);
        assert_eq!(labels(&pieces), names, "{tool:?}");
        for (piece, p) in pieces.iter().skip(1).zip(points) {
            let Prim::Label(_, at, ..) = piece else {
                panic!("{piece:?}");
            };
            let low = p == A || p == points[2];
            assert_eq!(at.y > p.y, low);
        }
    }
}
