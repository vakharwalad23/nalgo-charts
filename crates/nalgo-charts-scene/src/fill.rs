//! Filled polygons cut into trapezoids: a sweep over the columns the corners stand in, with the
//! edges between two columns ordered top to bottom and the non-zero rule picking what is inside.

use nalgo_charts_core::order::{float_key, sort_keys};
use nalgo_charts_core::paint::Point;

use crate::scene::{BATCH_VERTICES, Scene, Vertex};

/// Heights below this, in logical pixels, leave nothing to draw.
const FLAT: f64 = 1e-9;

/// An edge from its left end to its right one.
#[derive(Clone, Copy, Debug)]
struct Edge {
    left: Point,
    right: Point,
    /// Added to the winding below the edge: 1 when the outline runs right along it, else -1.
    turn: i32,
}

impl Edge {
    // The ends come back exactly, so neighbouring trapezoids share their corners
    fn y_at(&self, x: f64) -> f64 {
        if x <= self.left.x {
            self.left.y
        } else if x >= self.right.x {
            self.right.y
        } else {
            let t = (x - self.left.x) / (self.right.x - self.left.x);
            self.left.y + (self.right.y - self.left.y) * t
        }
    }
}

/// The part of an edge between two columns.
#[derive(Clone, Copy, Debug)]
struct Span {
    from: f64,
    to: f64,
    turn: i32,
}

/// Corners a trapezoid left on its right side, for the next one to start from.
#[derive(Clone, Copy, Debug)]
struct Side {
    top: f64,
    bottom: f64,
    first: u32,
}

/// Buffers of the sweep, kept between fills.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fill {
    points: Vec<Point>,
    order: Vec<(i64, usize)>,
    edges: Vec<Edge>,
    spans: Vec<Span>,
    sides: Vec<Side>,
    next_sides: Vec<Side>,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl Fill {
    /// Adds a polygon to `scene`; it may be concave or cross itself (an indicator band whose
    /// lines swap).
    pub(crate) fn add(&mut self, scene: &mut Scene, points: &[Point], color: u32) {
        self.points.clear();
        self.points
            .extend(points.iter().filter(|p| p.x.is_finite() && p.y.is_finite()));
        self.order.clear();
        self.order.extend(
            self.points
                .iter()
                .enumerate()
                .map(|(i, p)| (float_key(p.x), i)),
        );
        sort_keys(&mut self.order);
        self.edges.clear();
        self.sides.clear();
        let mut at = 0;
        while let Some(x) = self.column(at) {
            self.edges.retain(|e| e.right.x > x);
            while self.column(at) == Some(x) {
                self.start_edges(at);
                at += 1;
            }
            let Some(next) = self.column(at) else {
                break;
            };
            self.spans.clear();
            self.spans.extend(self.edges.iter().map(|e| Span {
                from: e.y_at(x),
                to: e.y_at(next),
                turn: e.turn,
            }));
            self.slab(scene, x, next, color);
        }
        self.flush(scene);
    }

    fn column(&self, at: usize) -> Option<f64> {
        self.order
            .get(at)
            .and_then(|(_, i)| self.points.get(*i))
            .map(|p| p.x)
    }

    // The outline's edges that run right from the corner at `at`; upright ones bound nothing
    fn start_edges(&mut self, at: usize) {
        let n = self.points.len();
        let Some(&(_, i)) = self.order.get(at) else {
            return;
        };
        let left = self.points[i];
        for (other, turn) in [((i + 1) % n, 1), ((i + n - 1) % n, -1)] {
            let right = self.points[other];
            if right.x > left.x {
                self.edges.push(Edge { left, right, turn });
            }
        }
    }

    // Fills between two columns, cutting again wherever edges cross in between
    fn slab(&mut self, scene: &mut Scene, mut x0: f64, x1: f64, color: u32) {
        // Every pair crosses at most once; the limit only guards against rounding
        for _ in 0..=self.spans.len() * self.spans.len() {
            order(&mut self.spans);
            let Some((t, pair)) = first_crossing(&self.spans) else {
                break;
            };
            let x = x0 + (x1 - x0) * t;
            self.trapezoids(x0, x, |s| s.from + (s.to - s.from) * t, color);
            for s in &mut self.spans {
                s.from += (s.to - s.from) * t;
            }
            // The two meet here, so from here on where they end decides their order
            self.spans[pair + 1].from = self.spans[pair].from;
            x0 = x;
        }
        self.trapezoids(x0, x1, |s| s.to, color);
        if self.vertices.len() + 4 * (self.spans.len() + 1) > BATCH_VERTICES / 2 {
            self.flush(scene);
        }
    }

    // One trapezoid from `x0` to `x1` for every run of non-zero winding
    fn trapezoids(&mut self, x0: f64, x1: f64, end: impl Fn(&Span) -> f64, color: u32) {
        if x1 <= x0 {
            return;
        }
        let mut winding = 0;
        let mut top: Option<Span> = None;
        for s in &self.spans {
            let outside = winding == 0;
            winding += s.turn;
            if outside {
                top = Some(*s);
                continue;
            }
            let (Some(t), 0) = (top, winding) else {
                continue;
            };
            let (t1, b1) = (end(&t), end(s));
            if s.from - t.from <= FLAT && b1 - t1 <= FLAT {
                continue;
            }
            let shared = self
                .sides
                .iter()
                .find(|side| side.top == t.from && side.bottom == s.from);
            let left = match shared {
                Some(side) => side.first,
                None => {
                    self.vertices.push(Vertex::solid(x0, t.from, color));
                    self.vertices.push(Vertex::solid(x0, s.from, color));
                    self.vertices.len() as u32 - 2
                }
            };
            let right = self.vertices.len() as u32;
            self.vertices.push(Vertex::solid(x1, t1, color));
            self.vertices.push(Vertex::solid(x1, b1, color));
            self.indices
                .extend([left, right, right + 1, left, right + 1, left + 1]);
            self.next_sides.push(Side {
                top: t1,
                bottom: b1,
                first: right,
            });
        }
        std::mem::swap(&mut self.sides, &mut self.next_sides);
        self.next_sides.clear();
    }

    fn flush(&mut self, scene: &mut Scene) {
        scene.push(&self.vertices, &self.indices);
        self.vertices.clear();
        self.indices.clear();
        self.sides.clear();
    }
}

// Top to bottom at the left column, then at the right one; the few edges alive at once arrive
// nearly in order, which an insertion sort takes in one pass
fn order(spans: &mut [Span]) {
    for i in 1..spans.len() {
        let mut k = i;
        while k > 0 && (spans[k].from, spans[k].to) < (spans[k - 1].from, spans[k - 1].to) {
            spans.swap(k, k - 1);
            k -= 1;
        }
    }
}

// The first place two edges swap, as a share of the way right, and the upper one of the pair;
// the first to swap are always neighbours
fn first_crossing(spans: &[Span]) -> Option<(f64, usize)> {
    let mut first: Option<(f64, usize)> = None;
    for (k, pair) in spans.windows(2).enumerate() {
        let (before, after) = (pair[1].from - pair[0].from, pair[0].to - pair[1].to);
        if after > FLAT && before > 0.0 {
            let t = before / (before + after);
            if t < 1.0 && first.is_none_or(|(at, _)| t < at) {
                first = Some((t, k));
            }
        }
    }
    first
}
