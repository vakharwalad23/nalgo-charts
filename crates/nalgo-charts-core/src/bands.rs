//! Session bands, such as the closing auction, snapped to whole bars of the timeframe. Mirrors
//! the web charts' band placement so every client shades the same bars.

use serde::{Deserialize, Serialize};

use crate::order::sort_by_key;

/// A shaded time range in milliseconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeBand {
    /// Start, included.
    pub from: i64,
    /// End, excluded.
    pub to: i64,
    /// Label, as the admin session config names it.
    pub label: String,
}

/// A band snapped to whole bars: the open times of its first and last bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedBand {
    /// Open time of the first bar.
    pub first: i64,
    /// Open time of the last bar.
    pub last: i64,
    /// Label; touching bands join theirs with ` / `.
    pub label: String,
}

// Open times of the bars a range touches: loaded bars, then slots after the last loaded bar
fn slots_of(band: &TimeBand, times: &[i64], period: i64) -> Option<(i64, i64)> {
    let mut first = None;
    let mut last = None;
    let start = times.partition_point(|t| *t <= band.from - period);
    for &time in times.get(start..).unwrap_or_default() {
        if time >= band.to {
            break;
        }
        first.get_or_insert(time);
        last = Some(time);
    }
    if let Some(&end) = times.last()
        && band.to > end + period
    {
        // The time axis extends past the last bar in whole periods, so later slots line up
        let from = ((band.from - end).div_euclid(period)).max(1);
        let to = (band.to - end + period - 1).div_euclid(period) - 1;
        if to >= from {
            first.get_or_insert(end + from * period);
            last = Some(end + to * period);
        }
    }
    Some((first?, last?))
}

/// Bands snapped to whole bars of the timeframe (`times` sorted), touching ones merged.
pub fn place_bands(bands: &[TimeBand], times: &[i64], period: i64) -> Vec<PlacedBand> {
    if period <= 0 || times.is_empty() {
        return Vec::new();
    }
    let mut placed: Vec<PlacedBand> = bands
        .iter()
        .filter(|b| b.to > b.from)
        .filter_map(|b| {
            // A range with no bar inside (before the bars or in a gap of them) shades nothing
            let (first, last) = slots_of(b, times, period)?;
            Some(PlacedBand {
                first,
                last,
                label: b.label.clone(),
            })
        })
        .collect();
    sort_by_key(&mut placed, |b| b.first);
    let mut merged: Vec<PlacedBand> = Vec::new();
    for band in placed {
        if let Some(previous) = merged.last_mut()
            && band.first <= previous.last + period
        {
            previous.last = previous.last.max(band.last);
            if !previous.label.split(" / ").any(|l| l == band.label) {
                previous.label = format!("{} / {}", previous.label, band.label);
            }
            continue;
        }
        merged.push(band);
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgo_charts_time::Date;

    const MINUTE: i64 = 60_000;

    fn at_on(day: i8, clock: &str) -> i64 {
        let (h, m) = clock.split_once(':').unwrap();
        let date = Date::new(2026, 10, day).ok().unwrap();
        let local = date
            .checked_at(h.parse().unwrap(), m.parse().unwrap(), 0)
            .unwrap();
        nalgo_charts_time::Timestamp::from_local(local, nalgo_charts_time::ist())
            .unwrap()
            .as_millisecond()
    }

    fn at(clock: &str) -> i64 {
        at_on(16, clock)
    }

    fn next_day(clock: &str) -> i64 {
        at_on(17, clock)
    }

    fn auction() -> TimeBand {
        TimeBand {
            from: at("15:15"),
            to: at("15:35"),
            label: "Closing auction".into(),
        }
    }

    fn grid_on(day: fn(&str) -> i64, first: &str, end: &str, minutes: i64) -> Vec<i64> {
        let mut times = Vec::new();
        let mut t = day(first);
        while t < day(end) {
            times.push(t);
            t += minutes * MINUTE;
        }
        times
    }

    fn grid(first: &str, end: &str, minutes: i64) -> Vec<i64> {
        grid_on(at, first, end, minutes)
    }

    fn placed(first: i64, last: i64, label: &str) -> PlacedBand {
        PlacedBand {
            first,
            last,
            label: label.into(),
        }
    }

    #[test]
    fn covers_the_one_minute_bars_inside_the_window() {
        assert_eq!(
            place_bands(&[auction()], &grid("09:15", "15:40", 1), MINUTE),
            vec![placed(at("15:15"), at("15:34"), "Closing auction")]
        );
    }

    #[test]
    fn covers_whole_bars_that_only_touch_the_window_on_larger_timeframes() {
        assert_eq!(
            place_bands(&[auction()], &grid("09:15", "15:40", 25), 25 * MINUTE),
            vec![placed(at("15:05"), at("15:30"), "Closing auction")]
        );
        assert_eq!(
            place_bands(&[auction()], &grid("09:15", "15:40", 60), 60 * MINUTE),
            vec![placed(at("15:15"), at("15:15"), "Closing auction")]
        );
    }

    #[test]
    fn merges_parts_of_one_window_into_a_single_band_named_once_per_name() {
        let parts = [
            TimeBand {
                from: at("15:15"),
                to: at("15:16"),
                label: "Auction start".into(),
            },
            TimeBand {
                from: at("15:16"),
                to: at("15:28"),
                label: "Auction orders".into(),
            },
            TimeBand {
                from: at("15:28"),
                to: at("15:35"),
                label: "Auction orders".into(),
            },
        ];
        assert_eq!(
            place_bands(&parts, &grid("09:15", "15:40", 5), 5 * MINUTE),
            vec![placed(
                at("15:15"),
                at("15:30"),
                "Auction start / Auction orders"
            )]
        );
    }

    #[test]
    fn keeps_one_band_per_day_and_never_merges_across_the_night() {
        let mut times = grid("09:15", "15:40", 60);
        times.extend(grid_on(next_day, "09:15", "15:40", 60));
        let second = TimeBand {
            from: next_day("15:15"),
            to: next_day("15:35"),
            label: "Closing auction".into(),
        };
        assert_eq!(
            place_bands(&[second, auction()], &times, 60 * MINUTE),
            vec![
                placed(at("15:15"), at("15:15"), "Closing auction"),
                placed(next_day("15:15"), next_day("15:15"), "Closing auction"),
            ]
        );
    }

    #[test]
    fn extends_past_the_last_bar_in_whole_bars_while_the_day_is_still_running() {
        let want = vec![placed(at("15:15"), at("15:30"), "Closing auction")];
        assert_eq!(
            place_bands(&[auction()], &grid("09:15", "15:20", 5), 5 * MINUTE),
            want
        );
        assert_eq!(
            place_bands(&[auction()], &grid("09:15", "14:00", 5), 5 * MINUTE),
            want
        );
    }

    #[test]
    fn skips_windows_with_no_bar_inside_before_the_bars_or_in_a_gap() {
        let mut times = grid("09:15", "15:15", 1);
        times.extend(grid_on(next_day, "09:15", "15:15", 1));
        let earlier = TimeBand {
            from: at_on(15, "15:15"),
            to: at_on(15, "15:35"),
            label: "Closing auction".into(),
        };
        assert_eq!(place_bands(&[earlier, auction()], &times, MINUTE), vec![]);
    }

    #[test]
    fn ignores_empty_or_reversed_windows_and_charts_without_bars() {
        let times = grid("09:15", "15:40", 1);
        let empty = TimeBand {
            to: auction().from,
            ..auction()
        };
        assert_eq!(place_bands(&[empty], &times, MINUTE), vec![]);
        assert_eq!(place_bands(&[auction()], &[], MINUTE), vec![]);
        assert_eq!(place_bands(&[auction()], &times, 0), vec![]);
    }
}
