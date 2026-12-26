//! Strokes and circles as scene triangles.

use nalgo_charts_core::paint::{Point, Stroke};

use crate::scene::{Scene, Vertex, color_word};

/// Widest stroke drawn without joins; wider ones get round joins at every bend, like the
/// Flutter painter's round stroke join.
const JOIN_WIDTH: f64 = 1.5;
/// Device pixels of arc per circle segment.
const ARC_STEP: f64 = 3.0;

/// Adds a stroke: one quad per segment (or per dash), round joins when wide.
pub(crate) fn stroke(scene: &mut Scene, points: &[Point], stroke: Stroke) {
    // A hairline still covers one device pixel, as Skia and Impeller draw it
    let width = stroke.width.max(1.0 / scene.scale());
    let color = color_word(stroke.color);
    let pattern = stroke.dash.pattern();
    if pattern.is_empty() {
        scene.quads(
            points.windows(2).filter_map(|p| segment(p[0], p[1], width)),
            points.len().saturating_sub(1),
            color,
        );
        if width > JOIN_WIDTH {
            for p in points.iter().skip(1).take(points.len().saturating_sub(2)) {
                circle(scene, *p, width / 2.0, color);
            }
        }
        return;
    }
    // The pattern runs on across bends, as one dashed path does in the Flutter painter
    let (mut on, mut phase) = (true, 0);
    let mut left = pattern[0];
    for pair in points.windows(2) {
        let (mut a, b) = (pair[0], pair[1]);
        let mut length = distance(a, b);
        while length > 1e-9 {
            let step = length.min(left);
            let t = step / length;
            let c = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            if on && let Some(corners) = segment(a, c, width) {
                scene.quad(corners, color);
            }
            a = c;
            length -= step;
            left -= step;
            if left <= 1e-9 {
                on = !on;
                phase = (phase + 1) % pattern.len();
                left = pattern[phase];
            }
        }
    }
}

fn distance(a: Point, b: Point) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

// The corners of a segment `width` wide; `None` for one with no length
fn segment(a: Point, b: Point, width: f64) -> Option<[(f64, f64); 4]> {
    let length = distance(a, b);
    if length <= 1e-9 {
        return None;
    }
    let half = width / 2.0;
    let nx = -(b.y - a.y) / length * half;
    let ny = (b.x - a.x) / length * half;
    Some([
        (a.x + nx, a.y + ny),
        (b.x + nx, b.y + ny),
        (b.x - nx, b.y - ny),
        (a.x - nx, a.y - ny),
    ])
}

// Cosine and sine of at most an eighth of a turn by their series, within 1e-12; the general
// functions are 8 KB of the web module for this one use
fn small_turn(angle: f64) -> (f64, f64) {
    let square = angle * angle;
    let (mut cos, mut sin) = (1.0, 1.0);
    for k in [12.0, 10.0, 8.0, 6.0, 4.0, 2.0] {
        cos = 1.0 - cos * square / (k * (k - 1.0));
        sin = 1.0 - sin * square / (k * (k + 1.0));
    }
    (cos, sin * angle)
}

/// Adds a filled circle as a fan.
pub(crate) fn circle(scene: &mut Scene, c: Point, r: f64, color: u32) {
    let around = std::f64::consts::TAU * r * scene.scale();
    let n = ((around / ARC_STEP).ceil() as usize).clamp(8, 64);
    let mut vertices = Vec::with_capacity(n + 1);
    let mut indices = Vec::with_capacity(n * 3);
    vertices.push(Vertex::solid(c.x, c.y, color));
    let (cos, sin) = small_turn(std::f64::consts::TAU / n as f64);
    let (mut dx, mut dy) = (r, 0.0);
    for k in 0..n {
        vertices.push(Vertex::solid(c.x + dx, c.y + dy, color));
        (dx, dy) = (dx * cos - dy * sin, dx * sin + dy * cos);
        let (i, j) = (k as u32 + 1, (k as u32 + 1) % n as u32 + 1);
        indices.extend_from_slice(&[0, i, j]);
    }
    scene.push(&vertices, &indices);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_turn_matches_the_exact_functions() {
        for n in 8..=64 {
            let angle = std::f64::consts::TAU / f64::from(n);
            let (cos, sin) = small_turn(angle);
            assert!((cos - angle.cos()).abs() < 1e-12, "{n}");
            assert!((sin - angle.sin()).abs() < 1e-12, "{n}");
        }
    }
}
