use std::fmt;

use crate::{DAY_MS, Date, Timestamp};

/// Most an offset may be from UTC, in seconds; no place has ever been further away.
const MOST_OFFSET: i32 = 26 * 3_600;

/// The time zone a chart reads in: the UTC offset before its first change, then every change. The
/// chart knows no zone by name; the host takes the changes from its own time zone data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    first: i32,
    // When each offset starts, in ms, and the offset in seconds
    changes: Vec<(i64, i32)>,
}

/// Why a table of changes is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneError {
    /// The changes are not in order of time.
    Order,
    /// An offset is more than 26 hours from UTC.
    Offset,
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Order => "the offset changes are not in order of time",
            Self::Offset => "an offset is more than 26 hours from UTC",
        })
    }
}

impl std::error::Error for ZoneError {}

/// A moment on the clock of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    /// Date.
    pub date: Date,
    /// Seconds since the clock read 00:00.
    pub seconds: u32,
}

impl Local {
    /// Hour of the day, 0 to 23.
    pub const fn hour(self) -> u32 {
        self.seconds / 3_600
    }

    /// Minute of the hour.
    pub const fn minute(self) -> u32 {
        self.seconds / 60 % 60
    }
}

impl Zone {
    /// UTC.
    pub const UTC: Self = Self {
        first: 0,
        changes: Vec::new(),
    };

    /// A zone from the offset in seconds that holds first and the moments, in ms since the epoch,
    /// from which another holds.
    pub fn new(first: i32, changes: Vec<(i64, i32)>) -> Result<Self, ZoneError> {
        let far = |offset: i32| !(-MOST_OFFSET..=MOST_OFFSET).contains(&offset);
        if far(first) || changes.iter().any(|(_, offset)| far(*offset)) {
            return Err(ZoneError::Offset);
        }
        if !changes.is_sorted_by(|a, b| a.0 < b.0) {
            return Err(ZoneError::Order);
        }
        Ok(Self { first, changes })
    }

    /// A zone from pairs of numbers, a moment in ms and the offset in seconds from it on. The
    /// first offset also holds for all time before, and no pair is UTC.
    pub fn from_numbers(pairs: &[f64]) -> Result<Self, ZoneError> {
        let mut read = Vec::with_capacity(pairs.len() / 2);
        for [at, offset] in pairs.as_chunks::<2>().0 {
            if !at.is_finite() || !offset.is_finite() {
                return Err(ZoneError::Offset);
            }
            read.push((*at as i64, *offset as i32));
        }
        let first = read.first().map_or(0, |c| c.1);
        Self::new(first, read)
    }

    /// The zone as [`Zone::from_numbers`] reads it.
    pub fn to_numbers(&self) -> Vec<f64> {
        let first = (i64::MIN as f64, f64::from(self.first));
        let changes = self.changes.iter().map(|c| (c.0 as f64, f64::from(c.1)));
        std::iter::once(first)
            .chain(changes)
            .flat_map(<[f64; 2]>::from)
            .collect()
    }

    // The offset after the first `n` changes
    fn after(&self, n: usize) -> i32 {
        n.checked_sub(1)
            .and_then(|i| self.changes.get(i))
            .map_or(self.first, |c| c.1)
    }

    /// The offset from UTC at a moment, in seconds.
    pub fn offset_at(&self, ms: i64) -> i32 {
        // Charts read the present far more often than the past
        match self.changes.last() {
            Some((from, offset)) if ms >= *from => *offset,
            Some(_) => self.after(self.changes.partition_point(|c| c.0 <= ms)),
            None => self.first,
        }
    }

    /// What the clock shows at a moment given in ms since the epoch.
    pub fn local(&self, ms: i64) -> Local {
        let shown = ms.saturating_add(i64::from(self.offset_at(ms)) * 1_000);
        Local {
            date: Date::from_epoch_days(shown.div_euclid(DAY_MS)),
            seconds: (shown.rem_euclid(DAY_MS) / 1_000) as u32,
        }
    }

    /// The moment the clock shows `seconds` after 00:00 on a date. A time the clock skips gives
    /// the moment as much later, and one it shows twice the first of the two.
    pub fn moment(&self, date: Date, seconds: i64) -> Timestamp {
        let shown = i64::from(date.epoch_days()) * DAY_MS + seconds * 1_000;
        let back = |n: usize| shown - i64::from(self.after(n)) * 1_000;
        let near = self
            .changes
            .partition_point(|c| c.0 <= shown - i64::from(MOST_OFFSET) * 1_000);
        let ms = (near..=self.changes.len())
            .find(|n| self.changes.get(*n).is_none_or(|next| back(*n) < next.0))
            .map_or(shown, |n| {
                let started = n
                    .checked_sub(1)
                    .and_then(|i| self.changes.get(i))
                    .is_none_or(|c| back(n) >= c.0);
                back(if started { n } else { n - 1 })
            });
        Timestamp::default().plus_ms(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i32 = 3_600;

    // Changes of 2026: 8 March 07:00 UTC and 1 November 06:00 UTC
    fn new_york() -> Zone {
        Zone::new(
            -5 * HOUR,
            vec![
                (1_772_953_200_000, -4 * HOUR),
                (1_793_512_800_000, -5 * HOUR),
            ],
        )
        .unwrap()
    }

    fn date(month: u8, day: u8) -> Date {
        Date::new(2026, month, day).unwrap()
    }

    fn shown(zone: &Zone, ms: i64) -> String {
        let l = zone.local(ms);
        format!("{} {:02}:{:02}", l.date, l.hour(), l.minute())
    }

    #[test]
    fn the_clock_jumps_where_the_table_says() {
        let ny = new_york();
        assert_eq!(shown(&ny, 1_772_953_199_000), "2026-03-08 01:59");
        assert_eq!(shown(&ny, 1_772_953_200_000), "2026-03-08 03:00");
        assert_eq!(shown(&ny, 1_793_512_799_000), "2026-11-01 01:59");
        assert_eq!(shown(&ny, 1_793_512_800_000), "2026-11-01 01:00");
        assert_eq!(shown(&Zone::UTC, 0), "1970-01-01 00:00");
        let india = Zone::new(19_800, Vec::new()).unwrap();
        assert_eq!(shown(&india, -1), "1970-01-01 05:29");
    }

    #[test]
    fn a_skipped_time_moves_on_and_a_repeated_one_is_the_first() {
        let ny = new_york();
        let half_past_two = ny.moment(date(3, 8), 9_000);
        assert_eq!(shown(&ny, half_past_two.ms()), "2026-03-08 03:30");
        let first = ny.moment(date(11, 1), 5_400);
        assert_eq!(first.ms(), 1_793_512_800_000 - 1_800_000);
    }

    #[test]
    fn every_other_time_of_the_year_comes_back_as_it_was() {
        let ny = new_york();
        for day in date(1, 1).epoch_days()..date(12, 31).epoch_days() {
            for quarter in 0..96 {
                let (d, s) = (Date::from_epoch_days(i64::from(day)), quarter * 900);
                let l = ny.local(ny.moment(d, s).ms());
                let skipped = d == date(3, 8) && (7_200..10_800).contains(&s);
                let same = l
                    == Local {
                        date: d,
                        seconds: s as u32,
                    };
                assert_eq!(same, !skipped, "{d} {s}");
            }
        }
    }

    #[test]
    fn a_zone_reads_back_from_its_numbers() {
        let ny = new_york();
        let read = Zone::from_numbers(&ny.to_numbers()).unwrap();
        for ms in [0, 1_772_953_199_999, 1_772_953_200_000, 1_793_512_800_000] {
            assert_eq!(read.offset_at(ms), ny.offset_at(ms));
        }
        assert_eq!(Zone::from_numbers(&[]), Ok(Zone::UTC));
        assert_eq!(Zone::from_numbers(&[0.0, f64::NAN]), Err(ZoneError::Offset));
        let early = Zone::from_numbers(&[1e12, 3_600.0]).unwrap();
        assert_eq!(early.offset_at(0), 3_600);
    }

    #[test]
    fn a_table_out_of_order_or_out_of_range_is_refused() {
        assert_eq!(Zone::new(0, vec![(5, 0), (5, 1)]), Err(ZoneError::Order));
        assert_eq!(Zone::new(100_000, Vec::new()), Err(ZoneError::Offset));
        assert_eq!(Zone::new(0, vec![(5, i32::MIN)]), Err(ZoneError::Offset));
    }
}
