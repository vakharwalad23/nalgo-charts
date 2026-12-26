//! Straight lines on the bar axis: price against bar index, so nights, weekends and holidays
//! take no room, as the chart draws them.

use serde::Serialize;

/// A line `price = y0 + slope * (x - x0)` over bar indexes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Line {
    /// A bar index on the line.
    pub x0: f64,
    /// Price there.
    pub y0: f64,
    /// Price change per bar.
    pub slope: f64,
}

impl Line {
    /// The flat line at `price`.
    pub const fn flat(x0: f64, price: f64) -> Self {
        Self {
            x0,
            y0: price,
            slope: 0.0,
        }
    }

    /// The line through two points; `None` when they share a bar.
    pub fn through(a: (f64, f64), b: (f64, f64)) -> Option<Self> {
        let dx = b.0 - a.0;
        (dx != 0.0).then(|| Self {
            x0: a.0,
            y0: a.1,
            slope: (b.1 - a.1) / dx,
        })
    }

    /// Least squares through `points`; `None` for fewer than two distinct bars.
    pub fn fit(points: &[(f64, f64)]) -> Option<Self> {
        let n = points.len() as f64;
        if points.len() < 2 {
            return None;
        }
        let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
        let my = points.iter().map(|p| p.1).sum::<f64>() / n;
        let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
        if sxx == 0.0 {
            return None;
        }
        let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        Some(Self {
            x0: mx,
            y0: my,
            slope: sxy / sxx,
        })
    }

    /// Price at bar `x`.
    pub fn at(&self, x: f64) -> f64 {
        self.y0 + self.slope * (x - self.x0)
    }

    /// Largest and mean distance of `points` from the line.
    pub fn residuals(&self, points: &[(f64, f64)]) -> (f64, f64) {
        let d: Vec<f64> = points.iter().map(|p| (p.1 - self.at(p.0)).abs()).collect();
        let max = d.iter().copied().fold(0.0, f64::max);
        let mean = if d.is_empty() {
            0.0
        } else {
            d.iter().sum::<f64>() / d.len() as f64
        };
        (max, mean)
    }

    /// The bar index where two lines meet; `None` when parallel.
    pub fn meets(&self, other: &Self) -> Option<f64> {
        let ds = self.slope - other.slope;
        (ds.abs() > f64::EPSILON).then(|| {
            let x = other.x0;
            x + (other.y0 - self.at(x)) / ds
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_meets_and_measures() {
        let up = Line::fit(&[(0.0, 10.0), (2.0, 12.0), (4.0, 14.0)]).unwrap();
        assert!((up.slope - 1.0).abs() < 1e-12);
        assert!((up.at(10.0) - 20.0).abs() < 1e-12);
        let down = Line::through((0.0, 20.0), (5.0, 15.0)).unwrap();
        assert!((up.meets(&down).unwrap() - 5.0).abs() < 1e-12);
        assert_eq!(up.residuals(&[(1.0, 12.0)]), (1.0, 1.0));
        assert!(Line::fit(&[(1.0, 2.0), (1.0, 3.0)]).is_none());
        assert!(Line::flat(0.0, 5.0).meets(&Line::flat(3.0, 6.0)).is_none());
    }
}
