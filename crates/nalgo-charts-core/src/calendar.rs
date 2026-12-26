//! The exchange's calendar: its clock and its sessions, which say what trading day a moment is in.

use nalgo_charts_time::{DAY_MS, Date, Zone};

use crate::order::sort_by_key;

/// Longest session that belongs to one date: a day of 25 hours, where clocks go back.
const LONGEST_SESSION_MS: i64 = DAY_MS + 3_600_000;

/// The exchange's time zone and its sessions, opens and closes in ms.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Calendar {
    pub zone: Zone,
    sessions: Vec<(i64, i64)>,
}

impl Calendar {
    pub fn new(zone: Zone, sessions: &[(i64, i64)]) -> Self {
        let mut sessions: Vec<_> = sessions.iter().copied().filter(|(a, b)| b > a).collect();
        sort_by_key(&mut sessions, |s| s.0);
        Self { zone, sessions }
    }

    /// The sessions by open.
    pub fn sessions(&self) -> &[(i64, i64)] {
        &self.sessions
    }

    /// Sessions opened by a moment.
    pub fn opened(&self, ms: i64) -> usize {
        self.sessions.partition_point(|(open, _)| *open <= ms)
    }

    /// The session a moment falls in.
    pub fn session_at(&self, ms: i64) -> Option<(i64, i64)> {
        let last = self.opened(ms).checked_sub(1)?;
        self.sessions
            .get(last)
            .copied()
            .filter(|(_, close)| ms < *close)
    }

    /// The trading day of a moment: the date most of its session lies on, so a Sunday evening can
    /// be Monday's, or its date on the exchange's clock.
    pub fn date_of(&self, ms: i64) -> Date {
        let at = self
            .session_at(ms)
            .filter(|(open, close)| close - open <= LONGEST_SESSION_MS)
            .map_or(ms, |(open, close)| open + (close - open) / 2);
        self.zone.local(at).date
    }
}
