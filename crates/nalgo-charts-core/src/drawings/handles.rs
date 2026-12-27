//! Handles: the spots of a selected drawing a pointer takes to move part of it.

use super::DrawingTool;
use crate::paint::Point;

/// A spot that moves the time of one point and the price of one point, often the same one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// Where it sits.
    pub at: Point,
    /// The point whose time it moves, if any.
    pub time: Option<usize>,
    /// The point whose price it moves, if any.
    pub price: Option<usize>,
}

/// The handles of a drawing whose points sit at `pixels`: one on each point, and for a tool
/// that fills a box one on every corner and side. A brush path has none.
pub fn handles(tool: DrawingTool, pixels: &[Point]) -> Vec<Handle> {
    let at = |x, y, time, price| Handle {
        at: Point::new(x, y),
        time,
        price,
    };
    match (tool, pixels) {
        (DrawingTool::NalgoBrush, _) => Vec::new(),
        (
            DrawingTool::NalgoRect
            | DrawingTool::NalgoMeasure
            | DrawingTool::NalgoEllipse
            | DrawingTool::NalgoPriceRange
            | DrawingTool::NalgoDateRange
            | DrawingTool::NalgoGannBox,
            &[a, b],
        ) => {
            let (x, y) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            vec![
                at(a.x, a.y, Some(0), Some(0)),
                at(b.x, b.y, Some(1), Some(1)),
                at(a.x, b.y, Some(0), Some(1)),
                at(b.x, a.y, Some(1), Some(0)),
                at(a.x, y, Some(0), None),
                at(b.x, y, Some(1), None),
                at(x, a.y, None, Some(0)),
                at(x, b.y, None, Some(1)),
            ]
        }
        _ => pixels
            .iter()
            .enumerate()
            .map(|(i, p)| at(p.x, p.y, Some(i), Some(i)))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_has_a_handle_on_every_corner_and_side() {
        let pixels = [Point::new(10.0, 20.0), Point::new(50.0, 80.0)];
        let all = handles(DrawingTool::NalgoRect, &pixels);
        assert_eq!(all.len(), 8);
        let side = all.iter().find(|h| h.price.is_none()).unwrap();
        assert_eq!((side.at, side.time), (Point::new(10.0, 50.0), Some(0)));
        let corner = all.iter().find(|h| h.at == Point::new(50.0, 20.0)).unwrap();
        assert_eq!((corner.time, corner.price), (Some(1), Some(0)));
    }

    #[test]
    fn other_tools_have_one_on_each_point_and_a_brush_none() {
        let pixels = [Point::new(1.0, 2.0), Point::new(3.0, 4.0)];
        let all = handles(DrawingTool::Segment, &pixels);
        assert_eq!(all.len(), 2);
        assert_eq!((all[1].time, all[1].price), (Some(1), Some(1)));
        assert!(handles(DrawingTool::NalgoBrush, &pixels).is_empty());
    }
}
