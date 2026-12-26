//! Zigzag pivots scaled by volatility: a high is confirmed once price falls `depth` ATR from
//! it, a low once price rises as far. Confirmed pivots never move.

use serde::Serialize;

use crate::bars::Bar;

/// A confirmed swing high or low.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Pivot {
    /// Bar index of the extreme.
    pub index: u64,
    /// Bar open time of the extreme, Unix milliseconds.
    pub time: i64,
    /// The high or low.
    pub price: f64,
    /// A high (else a low).
    pub high: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    index: u64,
    time: i64,
    price: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seeking {
    Either,
    High,
    Low,
}

/// One scale's zigzag.
#[derive(Clone, Debug)]
pub(crate) struct Zigzag {
    depth: f64,
    min_bars: u64,
    seeking: Seeking,
    hi: Option<Point>,
    lo: Option<Point>,
    last: Option<u64>,
}

fn higher(a: Option<Point>, b: Point) -> Point {
    match a {
        Some(a) if a.price >= b.price => a,
        _ => b,
    }
}

fn lower(a: Option<Point>, b: Point) -> Point {
    match a {
        Some(a) if a.price <= b.price => a,
        _ => b,
    }
}

impl Zigzag {
    pub(crate) fn new(depth: f64, min_bars: u64) -> Self {
        Self {
            depth,
            min_bars,
            seeking: Seeking::Either,
            hi: None,
            lo: None,
            last: None,
        }
    }

    /// The running extreme a pivot would be confirmed at, as `(index, time, price, high)`.
    pub(crate) fn tentative(&self) -> Option<Pivot> {
        let (point, high) = match self.seeking {
            Seeking::High => (self.hi?, true),
            Seeking::Low => (self.lo?, false),
            Seeking::Either => return None,
        };
        Some(Pivot {
            index: point.index,
            time: point.time,
            price: point.price,
            high,
        })
    }

    /// Takes a closed bar and the ATR after it; returns a pivot it confirmed.
    pub(crate) fn update(&mut self, index: u64, bar: &Bar, atr: Option<f64>) -> Option<Pivot> {
        // A bar with no range (a single print) neither sets nor confirms an extreme
        if bar.high <= bar.low {
            return None;
        }
        let high = Point {
            index,
            time: bar.time,
            price: bar.high,
        };
        let low = Point {
            index,
            time: bar.time,
            price: bar.low,
        };
        match self.seeking {
            Seeking::Either => {
                self.hi = Some(higher(self.hi, high));
                self.lo = Some(lower(self.lo, low));
            }
            Seeking::High => self.hi = Some(higher(self.hi, high)),
            Seeking::Low => self.lo = Some(lower(self.lo, low)),
        }
        let turn = self.depth * atr?;
        if self
            .last
            .is_some_and(|l| index.saturating_sub(l) < self.min_bars)
        {
            return None;
        }
        let fell = self
            .hi
            .filter(|h| bar.low <= h.price - turn && h.index < index);
        let rose = self
            .lo
            .filter(|l| bar.high >= l.price + turn && l.index < index);
        let confirm_high = match (self.seeking, fell, rose) {
            (Seeking::Low, _, Some(_)) => false,
            (Seeking::High, Some(_), _) => true,
            (Seeking::Either, Some(h), Some(l)) => h.index <= l.index,
            (Seeking::Either, Some(_), None) => true,
            (Seeking::Either, None, Some(_)) => false,
            _ => return None,
        };
        let (point, high_pivot) = if confirm_high {
            self.seeking = Seeking::Low;
            // The bar that confirms is the lowest since the high, else it would have confirmed
            self.lo = Some(low);
            (fell?, true)
        } else {
            self.seeking = Seeking::High;
            self.hi = Some(high);
            (rose?, false)
        };
        self.last = Some(point.index);
        Some(Pivot {
            index: point.index,
            time: point.time,
            price: point.price,
            high: high_pivot,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(time: i64, high: f64, low: f64) -> Bar {
        Bar {
            time,
            open: low,
            high,
            low,
            close: (high + low) / 2.0,
            volume: 0.0,
        }
    }

    fn run(z: &mut Zigzag, bars: &[(f64, f64)]) -> Vec<Pivot> {
        bars.iter()
            .enumerate()
            .filter_map(|(i, (h, l))| {
                z.update(i as u64, &bar(i as i64 * 60_000, *h, *l), Some(1.0))
            })
            .collect()
    }

    #[test]
    fn highs_and_lows_alternate_and_need_the_full_turn() {
        let mut z = Zigzag::new(3.0, 2);
        let bars = [
            (10.0, 9.0),
            (12.0, 11.0),
            (15.0, 14.0),
            (13.0, 12.5),
            (12.5, 11.5),
            (11.0, 10.0),
            (13.0, 12.0),
            (14.0, 13.5),
            (12.0, 11.5),
        ];
        let pivots = run(&mut z, &bars);
        let seen: Vec<(u64, bool)> = pivots.iter().map(|p| (p.index, p.high)).collect();
        assert_eq!(seen, [(0, false), (2, true), (5, false)]);
        assert_eq!(pivots[1].price, 15.0);
        assert_eq!(z.tentative().map(|p| (p.index, p.high)), Some((7, true)));
    }

    #[test]
    fn a_confirmed_pivot_never_moves_and_locked_bars_are_skipped() {
        let mut z = Zigzag::new(2.0, 1);
        let first = run(&mut z, &[(10.0, 9.0), (13.0, 12.0), (11.0, 10.5)]);
        assert_eq!(first.len(), 2);
        let p = first[1];
        assert!(z.update(3, &bar(180, 20.0, 20.0), Some(1.0)).is_none());
        assert_eq!(z.tentative().map(|t| t.price), Some(10.5));
        assert_eq!(p.index, 1);
    }
}
