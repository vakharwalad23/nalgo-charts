//! The time left in the forming bar, shown under the last price tag from the host's clock.

use super::{Chart, ChartType};

const SECOND_MS: i64 = 1_000;
const HOUR_MS: i64 = 3_600 * SECOND_MS;
/// Bars shorter than this count down in milliseconds.
const SHORT_MS: i64 = 10 * SECOND_MS;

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

    /// When the forming bar closes: when the next one opens, or at its last session's close when
    /// the sessions are known. `None` when the last bar is closed or counts trades.
    pub fn bar_close_ms(&self) -> Option<i64> {
        // A brick closes on price, not on time
        if self.settings.chart_type == ChartType::Renko || self.bars.closed() >= self.bars.len() {
            return None;
        }
        let open = self.bars.last()?.time;
        self.bars.step().close_of(open, &self.calendar)
    }

    /// The countdown text, when it shows: on, a time set, and the forming bar not yet closed.
    pub(crate) fn countdown_text(&self) -> Option<String> {
        if !self.settings.countdown {
            return None;
        }
        let left = self.bar_close_ms()?.checked_sub(self.now?)?;
        (left >= 0).then(|| {
            // Whole seconds rounded up, and from a day on whole hours, which do not flicker
            let hours = (left + SECOND_MS - 1) / HOUR_MS;
            if hours >= 24 {
                return self.locale.span(hours * HOUR_MS);
            }
            time_left(left, self.bars.period_ms() < SHORT_MS)
        })
    }
}

// Whole seconds rounded up, so the text reads 00:00 exactly at the close; days and hours from a
// day on, and milliseconds on a bar too short for its seconds to say much
fn time_left(ms: i64, short: bool) -> String {
    if short {
        let (whole, rest) = (ms / SECOND_MS, ms % SECOND_MS);
        return format!("{:02}:{:02}.{rest:03}", whole / 60, whole % 60);
    }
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
