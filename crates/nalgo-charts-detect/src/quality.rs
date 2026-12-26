//! Quality score from 1 to 10: the average of the parts that apply. A ranking for filtering, not
//! a probability.

use crate::bars::{Bar, Recent};
use crate::pivots::Pivot;

/// Parts known when a pattern is found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Parts {
    fit: f64,
    touches: f64,
    uniformity: f64,
    trend: Option<f64>,
}

impl Parts {
    pub(crate) fn of(pivots: &[Pivot], fit: f64, extra: usize, bars: &Recent, atr: f64) -> Self {
        let gaps: Vec<f64> = pivots
            .windows(2)
            .map(|w| (w[1].index - w[0].index) as f64)
            .collect();
        let uniformity = if gaps.is_empty() {
            5.0
        } else {
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            let var = gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64;
            let cv = if mean > 0.0 { var.sqrt() / mean } else { 1.0 };
            10.0 * (1.0 - cv)
        };
        // The move into the pattern, over as many bars as the pattern lasts
        let trend = match (pivots.first(), pivots.last()) {
            (Some(first), Some(last)) => {
                let span = last.index - first.index;
                first
                    .index
                    .checked_sub(span.max(1))
                    .and_then(|i| bars.at(i))
                    .map(|b| 2.0 * (first.price - b.close).abs() / atr)
            }
            _ => None,
        };
        Self {
            fit: 10.0 * (1.0 - fit),
            touches: 5.0 + 2.5 * extra as f64,
            uniformity,
            trend,
        }
    }

    /// The score while forming.
    pub(crate) fn score(&self) -> u8 {
        average(&self.list())
    }

    /// The score at a breakout bar: adds its strength (range against the pattern's average bar
    /// range) and, with volume, its volume against the average.
    pub(crate) fn at_breakout(&self, bar: &Bar, mean_range: f64, volume: Option<f64>) -> u8 {
        let mut parts = self.list();
        if mean_range > 0.0 {
            parts.push(5.0 * (bar.high - bar.low) / mean_range);
        }
        if let Some(avg) = volume {
            parts.push(5.0 * bar.volume / avg);
        }
        average(&parts)
    }

    fn list(&self) -> Vec<f64> {
        let mut parts = vec![self.fit, self.touches, self.uniformity];
        parts.extend(self.trend);
        parts
    }
}

fn average(parts: &[f64]) -> u8 {
    let n = parts.len().max(1) as f64;
    let mean = parts.iter().map(|p| p.clamp(0.0, 10.0)).sum::<f64>() / n;
    mean.round().clamp(1.0, 10.0) as u8
}

/// Average high-low range of the kept bars from `from` to `to`.
pub(crate) fn mean_range(bars: &Recent, from: u64, to: u64) -> f64 {
    let (sum, n) = bars.span(from, to).fold((0.0, 0usize), |(s, n), k| {
        (s + k.bar.high - k.bar.low, n + 1)
    });
    if n == 0 { 0.0 } else { sum / n as f64 }
}
