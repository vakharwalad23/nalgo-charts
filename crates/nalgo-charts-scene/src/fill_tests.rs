use nalgo_charts_core::paint::Point;

use crate::Scene;
use crate::fill::Fill;

const SIDE: f64 = 40.0;

// A small repeatable generator, so a failing polygon comes back on every run
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 40) as f64 / (1u64 << 24) as f64
    }
}

fn filled(points: &[Point]) -> Scene {
    let mut scene = Scene::default();
    scene.begin(SIDE, SIDE, 1.0);
    Fill::default().add(&mut scene, points, 1);
    scene
}

fn corners(scene: &Scene) -> impl Iterator<Item = [(f64, f64); 3]> + '_ {
    scene.indices.chunks(3).map(|t| {
        [t[0], t[1], t[2]].map(|i| {
            let v = scene.vertices[i as usize];
            (f64::from(v.x), f64::from(v.y))
        })
    })
}

// How many triangles cover a place; a place close to an edge has no answer
fn covers(scene: &Scene, x: f64, y: f64) -> Option<usize> {
    let mut count = 0;
    for t in corners(scene) {
        let side = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let d = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
        if d.iter().all(|v| *v > 1e-3) || d.iter().all(|v| *v < -1e-3) {
            count += 1;
        } else if d.iter().all(|v| *v > -1e-3) || d.iter().all(|v| *v < 1e-3) {
            return None;
        }
    }
    Some(count)
}

fn winding(points: &[Point], x: f64, y: f64) -> i32 {
    let mut n = 0;
    for (k, a) in points.iter().enumerate() {
        let b = points[(k + 1) % points.len()];
        let side = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        if a.y <= y && b.y > y && side > 0.0 {
            n += 1;
        } else if a.y > y && b.y <= y && side < 0.0 {
            n -= 1;
        }
    }
    n
}

fn check(points: &[Point]) {
    let scene = filled(points);
    let mut seen = 0;
    for row in 0..20 {
        for column in 0..20 {
            let (x, y) = (f64::from(column) * 2.0 + 0.77, f64::from(row) * 2.0 + 0.31);
            if let Some(n) = covers(&scene, x, y) {
                let inside = usize::from(winding(points, x, y) != 0);
                assert_eq!(n, inside, "at {x} {y} of {points:?}");
                seen += 1;
            }
        }
    }
    assert!(seen > 200, "too many places lie on edges: {seen}");
}

#[test]
fn any_polygon_covers_its_non_zero_area_once() {
    let mut seeded = Seeded(7);
    for round in 0..400 {
        let n = 3 + round % 12;
        let points: Vec<Point> = (0..n)
            .map(|_| Point::new(seeded.next() * SIDE, seeded.next() * SIDE))
            .collect();
        check(&points);
    }
}

#[test]
fn corners_on_shared_columns_and_rows_cover_once() {
    let mut seeded = Seeded(11);
    for round in 0..400 {
        let n = 3 + round % 10;
        let on_grid = |v: f64| (v * 5.0).floor() * 8.0;
        let points: Vec<Point> = (0..n)
            .map(|_| Point::new(on_grid(seeded.next()), on_grid(seeded.next())))
            .collect();
        check(&points);
    }
}

#[test]
fn a_band_shares_corners_between_its_columns() {
    let n = 100;
    let edge = |y: f64| move |i: u32| Point::new(f64::from(i) * 0.4, y + f64::from(i % 3));
    let mut points: Vec<Point> = (0..n).map(edge(5.0)).collect();
    points.extend((0..n).rev().map(edge(20.0)));
    check(&points);
    let scene = filled(&points);
    assert_eq!(scene.vertices.len(), 2 * n as usize);
    assert_eq!(scene.indices.len(), 6 * (n as usize - 1));
}

#[test]
fn a_wide_fill_stays_within_the_batch_limit() {
    let n = 40_000;
    let x = |i: u32| f64::from(i) * SIDE / f64::from(n);
    let mut points: Vec<Point> = (0..n).map(|i| Point::new(x(i), 5.0)).collect();
    points.extend((0..n).rev().map(|i| Point::new(x(i), 20.0)));
    let scene = filled(&points);
    assert!(scene.batches.len() > 1);
    for b in &scene.batches {
        let run = &scene.indices[b.first as usize..(b.first + b.count) as usize];
        assert!(run.iter().all(|i| i - b.base < 65_536));
    }
}
