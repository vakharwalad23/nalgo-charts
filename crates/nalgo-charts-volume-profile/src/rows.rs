//! A volume profile from bars: volume by price row, the point of control and the value area.
//! Bars hold no trades inside them, so each bar's volume is spread evenly over its range.

use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::number::within;

/// Share of the volume the value area holds.
pub const VALUE_AREA_SHARE: f64 = 0.7;

/// Volume by price row, lowest row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// Bottom of the lowest row.
    pub low: f64,
    /// Top of the highest row.
    pub high: f64,
    /// Up and down volume per row; up when the bar closed at or above its open.
    pub rows: Vec<(f64, f64)>,
    /// Row with the most volume, the point of control.
    pub poc: usize,
    /// First and last row of the value area, inclusive.
    pub value_area: (usize, usize),
}

impl Profile {
    /// Height of one row in price.
    pub fn row_height(&self) -> f64 {
        (self.high - self.low) / self.rows.len().max(1) as f64
    }

    /// Price at the middle of a row.
    pub fn row_mid(&self, row: usize) -> f64 {
        self.low + (row as f64 + 0.5) * self.row_height()
    }

    /// Most volume in one row.
    pub fn most(&self) -> f64 {
        self.rows.iter().map(|(u, d)| u + d).fold(0.0, f64::max)
    }
}

fn usable(b: &Bar) -> bool {
    b.low.is_finite()
        && b.high.is_finite()
        && b.high >= b.low
        && b.volume.is_finite()
        && b.volume > 0.0
}

/// The profile of `bars` in `rows` rows; `None` without rows or without volume.
pub fn profile(bars: &[Bar], rows: usize) -> Option<Profile> {
    if rows == 0 {
        return None;
    }
    let (low, high) =
        bars.iter()
            .filter(|b| usable(b))
            .fold(None, |acc: Option<(f64, f64)>, b| match acc {
                None => Some((b.low, b.high)),
                Some((lo, hi)) => Some((lo.min(b.low), hi.max(b.high))),
            })?;
    let span = high - low;
    let mut out = vec![(0.0, 0.0); rows];
    let row_of = |price: f64| -> usize {
        if span <= 0.0 {
            return 0;
        }
        (((price - low) / span * rows as f64) as usize).min(rows - 1)
    };
    for b in bars.iter().filter(|b| usable(b)) {
        let up = b.close >= b.open;
        let mut add = |row: usize, v: f64| {
            if let Some(slot) = out.get_mut(row) {
                if up {
                    slot.0 += v;
                } else {
                    slot.1 += v;
                }
            }
        };
        let range = b.high - b.low;
        if range <= 0.0 || span <= 0.0 {
            add(row_of(within(b.close, low, high)), b.volume);
            continue;
        }
        let step = span / rows as f64;
        for row in row_of(b.low)..=row_of(b.high) {
            let bottom = low + row as f64 * step;
            let overlap = (b.high.min(bottom + step) - b.low.max(bottom)).max(0.0);
            add(row, b.volume * overlap / range);
        }
    }
    let total: f64 = out.iter().map(|(u, d)| u + d).sum();
    if total <= 0.0 {
        return None;
    }
    let volume = |row: usize| out.get(row).map_or(0.0, |(u, d)| u + d);
    let poc = (0..rows).fold(0, |best, row| {
        if volume(row) > volume(best) {
            row
        } else {
            best
        }
    });
    let (mut lo, mut hi) = (poc, poc);
    let mut held = volume(poc);
    while held < total * VALUE_AREA_SHARE && (lo > 0 || hi + 1 < rows) {
        let below = if lo > 0 { volume(lo - 1) } else { -1.0 };
        let above = if hi + 1 < rows { volume(hi + 1) } else { -1.0 };
        if above >= below {
            hi += 1;
            held += above;
        } else {
            lo -= 1;
            held += below;
        }
    }
    let (low, high) = if span > 0.0 {
        (low, high)
    } else {
        (low - 0.5, high + 0.5)
    };
    Some(Profile {
        low,
        high,
        rows: out,
        poc,
        value_area: (lo, hi),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(open: f64, high: f64, low: f64, close: f64, volume: f64) -> Bar {
        Bar {
            time: 0,
            open,
            high,
            low,
            close,
            volume,
        }
    }

    fn total(p: &Profile) -> f64 {
        p.rows.iter().map(|(u, d)| u + d).sum()
    }

    #[test]
    fn volume_spreads_over_the_range_and_is_kept() {
        let bars = [
            bar(100.0, 110.0, 100.0, 108.0, 100.0),
            bar(108.0, 110.0, 105.0, 101.0, 50.0),
        ];
        let p = profile(&bars, 10).unwrap();
        assert!((total(&p) - 150.0).abs() < 1e-9);
        assert_eq!((p.low, p.high), (100.0, 110.0));
        assert!((p.rows[0].0 - 10.0).abs() < 1e-9);
        assert_eq!(p.rows[0].1, 0.0);
        assert!((p.rows[9].1 - 10.0).abs() < 1e-9);
        assert!((p.rows[9].0 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_flat_bar_fills_the_row_of_its_close() {
        let bars = [
            bar(100.0, 110.0, 100.0, 105.0, 10.0),
            bar(104.0, 104.0, 104.0, 104.0, 40.0),
        ];
        let p = profile(&bars, 10).unwrap();
        assert!((p.rows[4].0 - 41.0).abs() < 1e-9);
        assert_eq!(p.poc, 4);
    }

    #[test]
    fn the_value_area_grows_from_the_poc_to_seventy_percent() {
        let mut bars: Vec<Bar> = (0..10)
            .map(|i| bar(i as f64, i as f64 + 1.0, i as f64, i as f64 + 1.0, 1.0))
            .collect();
        bars.push(bar(5.0, 6.0, 5.0, 6.0, 18.0));
        let p = profile(&bars, 10).unwrap();
        assert_eq!(p.poc, 5);
        let (lo, hi) = p.value_area;
        let held: f64 = (lo..=hi).map(|r| p.rows[r].0 + p.rows[r].1).sum();
        assert!(held >= total(&p) * VALUE_AREA_SHARE);
        assert_eq!((lo, hi), (5, 6));
        assert!((p.row_mid(5) - 5.5).abs() < 1e-9);
    }

    #[test]
    fn ties_pick_the_lowest_poc_and_the_upper_neighbour() {
        let bars = [bar(0.0, 2.0, 0.0, 2.0, 2.0)];
        let p = profile(&bars, 4).unwrap();
        assert_eq!(p.poc, 0);
        assert_eq!(p.value_area, (0, 2));
    }

    #[test]
    fn nothing_to_profile_gives_none() {
        assert_eq!(profile(&[], 10), None);
        assert_eq!(profile(&[bar(1.0, 2.0, 1.0, 2.0, 0.0)], 10), None);
        assert_eq!(profile(&[bar(1.0, 2.0, 1.0, 2.0, 5.0)], 0), None);
        let flat = profile(&[bar(5.0, 5.0, 5.0, 5.0, 3.0)], 10).unwrap();
        assert_eq!(flat.rows[0].0, 3.0);
        assert!(flat.high > flat.low);
    }
}
