//! The time left in the forming bar, shown under the last price tag from the host's clock.

use super::Chart;

const SECOND_MS: i64 = 1_000;

impl Chart {
    /// Sets the current time the countdown reads, or `None` to hide it. True when the shown
    /// text changed; only then does the revision move, so a host may call this every frame.
    pub fn set_now(&mut self, now_ms: Option<i64>) -> bool {
        let before = self.countdown_text();
        self.now = now_ms;
        let changed = self.countdown_text() != before;
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// When the forming bar closes: its open plus the period, cut at the close of the session
    /// that holds it when the sessions are known. `None` when the last bar is closed.
    pub fn bar_close_ms(&self) -> Option<i64> {
        // A brick closes on price, not on time
        if self.renko.is_some() || self.bars.closed() >= self.bars.len() {
            return None;
        }
        let open = self.bars.last()?.time;
        let end = open.saturating_add(self.bars.period_ms());
        let session_close = self
            .sessions
            .iter()
            .find(|(from, to)| *from <= open && open < *to)
            .map(|(_, to)| *to);
        Some(session_close.map_or(end, |close| end.min(close)))
    }

    /// The countdown text, when it shows: on, a time set, and the forming bar not yet closed.
    pub(crate) fn countdown_text(&self) -> Option<String> {
        if !self.settings.countdown {
            return None;
        }
        let left = self.bar_close_ms()?.checked_sub(self.now?)?;
        (left >= 0).then(|| time_left(left))
    }
}

// Whole seconds rounded up, so the text reads 00:00 exactly at the close
fn time_left(ms: i64) -> String {
    let secs = (ms + SECOND_MS - 1) / SECOND_MS;
    let (h, m, s) = (secs / 3_600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(test)]
#[path = "countdown_tests.rs"]
mod tests;
