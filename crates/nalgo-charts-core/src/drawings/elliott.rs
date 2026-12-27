//! Elliott waves: a line through the turning points with the name of each wave.

use super::DrawingTool;
use super::geometry::{Ink, Prim};
use crate::paint::{Align, Point};

/// Distance of a name from its turning point, over it and under it.
const NAME_PX: (f64, f64) = (6.0, 16.0);

const fn names(tool: DrawingTool) -> &'static [&'static str] {
    match tool {
        DrawingTool::NalgoElliottImpulse => &["0", "1", "2", "3", "4", "5"],
        DrawingTool::NalgoElliottCorrection => &["0", "A", "B", "C"],
        DrawingTool::NalgoElliottTriangle => &["0", "A", "B", "C", "D", "E"],
        DrawingTool::NalgoElliottDoubleCombo => &["0", "W", "X", "Y"],
        DrawingTool::NalgoElliottTripleCombo => &["0", "W", "X", "Y", "X", "Z"],
        _ => &[],
    }
}

/// The wave through `points`, each name outside its turn: over a high and under a low.
pub(super) fn wave(out: &mut Vec<Prim>, tool: DrawingTool, points: &[Point]) {
    if points.len() > 1 {
        out.push(Prim::Path(points.to_vec()));
    }
    for (i, (p, name)) in points.iter().zip(names(tool)).enumerate() {
        let beside = if i == 0 {
            points.get(1)
        } else {
            points.get(i - 1)
        };
        let low = beside.is_some_and(|q| p.y > q.y);
        let y = if low {
            p.y + NAME_PX.1
        } else {
            p.y - NAME_PX.0
        };
        let at = Point::new(p.x, y);
        out.push(Prim::Label((*name).to_owned(), at, Align::Center, Ink::Own));
    }
}
