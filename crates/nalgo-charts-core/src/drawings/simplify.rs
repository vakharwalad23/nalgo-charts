//! Ramer-Douglas-Peucker simplification of a free-hand path.

use super::geometry::distance_to_segment;
use crate::paint::Point;

/// Indices of the points of `points` to keep so the path stays within `tolerance` pixels of the
/// original; the tolerance doubles until at most `most` points remain. The ends are always kept.
pub fn simplify_to(points: &[Point], tolerance: f64, most: usize) -> Vec<usize> {
    let mut tolerance = tolerance.max(f64::EPSILON);
    loop {
        let kept = simplify(points, tolerance);
        if kept.len() <= most.max(2) {
            return kept;
        }
        tolerance *= 2.0;
    }
}

fn simplify(points: &[Point], tolerance: f64) -> Vec<usize> {
    let n = points.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    for end in [0, n - 1] {
        if let Some(slot) = keep.get_mut(end) {
            *slot = true;
        }
    }
    let mut spans = vec![(0, n - 1)];
    while let Some((from, to)) = spans.pop() {
        let (Some(&a), Some(&b)) = (points.get(from), points.get(to)) else {
            continue;
        };
        let farthest = (from + 1..to)
            .filter_map(|i| Some((i, distance_to_segment(*points.get(i)?, a, b))))
            .fold(None, |best: Option<(usize, f64)>, (i, d)| match best {
                Some((_, far)) if far >= d => best,
                _ => Some((i, d)),
            });
        if let Some((i, d)) = farthest
            && d > tolerance
        {
            if let Some(slot) = keep.get_mut(i) {
                *slot = true;
            }
            spans.push((from, i));
            spans.push((i, to));
        }
    }
    (0..n).filter(|&i| keep.get(i) == Some(&true)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collinear_points_collapse_to_the_ends() {
        let line: Vec<Point> = (0..10)
            .map(|i| Point::new(i as f64, i as f64 * 2.0))
            .collect();
        assert_eq!(simplify_to(&line, 0.75, 512), vec![0, 9]);
    }

    #[test]
    fn corners_are_kept() {
        let path = [
            Point::new(0.0, 0.0),
            Point::new(5.0, 0.1),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ];
        assert_eq!(simplify_to(&path, 0.75, 512), vec![0, 2, 3]);
    }

    #[test]
    fn the_cap_raises_the_tolerance_until_it_holds() {
        let zigzag: Vec<Point> = (0..1000)
            .map(|i| Point::new(i as f64, if i % 2 == 0 { 0.0 } else { 3.0 }))
            .collect();
        let kept = simplify_to(&zigzag, 0.75, 100);
        assert!(kept.len() <= 100);
        assert_eq!(kept.first(), Some(&0));
        assert_eq!(kept.last(), Some(&999));
    }

    #[test]
    fn short_paths_stay_as_they_are() {
        assert!(simplify_to(&[], 1.0, 512).is_empty());
        assert_eq!(simplify_to(&[Point::new(1.0, 1.0)], 1.0, 512), vec![0]);
    }
}
