//! Bar replay: the bars after a past point are hidden and come back one by one, with
//! indicators following as if the bars closed live. The host steps on its own timer.

use super::events::{ChartEvent, Response};
use super::{Chart, Frame};
use crate::bars::{Bar, Bars, TickEffect};
use crate::locale::words;
use crate::paint::{Align, Baseline, Painter, Point, TextStyle};
use crate::plugin::Change;

/// The full bars kept aside while replay shows the first `shown` of them.
#[derive(Clone, Debug)]
pub(crate) struct Replay {
    pub(super) full: Bars,
    pub(super) shown: usize,
}

impl Replay {
    // Returns the close before the trade when the full bars took it, for alert checks
    pub(super) fn tick(&mut self, at_ms: i64, price: f64, volume: f64) -> Option<f64> {
        let before = self.full.last().map(|b| b.close);
        (self.full.tick(at_ms, price, volume) != TickEffect::Ignored)
            .then_some(before)
            .flatten()
    }

    pub(super) fn prepend(&mut self, older: Vec<Bar>) {
        self.shown += self.full.prepend(older);
    }

    // Bars filled in before the replay point move its count, never the bar it stands on
    pub(super) fn catch_up(&mut self, fresh: Vec<Bar>, last_forming: bool) -> bool {
        let place = self.shown.checked_sub(1).and_then(|i| {
            let at = self.full.get(i)?.time;
            let first = self.full.as_slice().partition_point(|b| b.time < at);
            Some((at, self.shown - first))
        });
        if !self.full.catch_up(fresh, last_forming) {
            return false;
        }
        if let Some((at, nth)) = place {
            let bars = self.full.as_slice();
            let first = bars.partition_point(|b| b.time < at);
            let past = bars.partition_point(|b| b.time <= at);
            self.shown = (first + nth).min(past).max(1);
        }
        true
    }
}

impl Chart {
    /// Starts replay, or moves its point, at the last bar opened at or before `at_ms` (the
    /// first bar when all are later). False without bars.
    pub fn start_replay(&mut self, at_ms: i64) -> bool {
        let full = match self.replay.take() {
            Some(replay) => replay.full,
            None => self.bars.clone(),
        };
        if full.is_empty() {
            return false;
        }
        let shown = full
            .as_slice()
            .partition_point(|b| b.time <= at_ms)
            .clamp(1, full.len());
        self.show_first(&full, shown);
        self.replay = Some(Replay { full, shown });
        self.reset_view();
        true
    }

    /// Shows the next bar as a closed bar; stepping onto the last bar ends replay. False when
    /// not replaying.
    pub fn replay_step(&mut self) -> bool {
        let Some(replay) = &mut self.replay else {
            return false;
        };
        if replay.shown + 1 >= replay.full.len() {
            self.stop_replay();
            return true;
        }
        let Some(&bar) = replay.full.get(replay.shown) else {
            return false;
        };
        replay.shown += 1;
        self.touch();
        if self.bars.push_closed(bar) {
            crate::heikin_ashi::sync(&mut self.heikin_ashi, self.bars.as_slice());
            self.view.on_bar_added();
            self.bars_changed(Change::Opened);
        }
        true
    }

    /// Hides the newest shown bar; false when not replaying or one bar is left.
    pub fn replay_back(&mut self) -> bool {
        let Some(replay) = self.replay.take() else {
            return false;
        };
        let shown = replay.shown.saturating_sub(1).max(1);
        let moved = shown != replay.shown;
        if moved {
            self.show_first(&replay.full, shown);
        }
        self.replay = Some(Replay {
            full: replay.full,
            shown,
        });
        moved
    }

    /// Ends replay and shows every bar again, the live one included.
    pub fn stop_replay(&mut self) -> bool {
        let Some(replay) = self.replay.take() else {
            return false;
        };
        self.touch();
        if self.renko.is_some() {
            // Trades and older bars met during replay went behind the bricks
            self.settle_series(None);
            return true;
        }
        self.bars = replay.full;
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
        self.land_view();
        true
    }

    /// Bars shown and bars in all while replaying.
    pub fn replay(&self) -> Option<(usize, usize)> {
        self.replay.as_ref().map(|r| (r.shown, r.full.len()))
    }

    /// Turns pick mode on or off: the next press on the price pane starts replay there.
    pub fn set_replay_pick(&mut self, on: bool) {
        self.touch();
        self.replay_pick = on;
    }

    /// Whether the next press starts replay.
    pub fn replay_pick(&self) -> bool {
        self.replay_pick
    }

    pub(super) fn pick_replay(&mut self, frame: &Frame, at: Point) -> Response {
        self.replay_pick = false;
        let index = self.bar_at(frame, at.x);
        let last = self.bars.len().saturating_sub(1);
        let bar = usize::try_from(index.max(0)).map_or(last, |i| i.min(last));
        match self.bars.get(bar).map(|b| b.time) {
            Some(time) if self.start_replay(time) => Response::with(ChartEvent::ReplayChanged),
            _ => Response::redraw(),
        }
    }

    pub(super) fn show_first(&mut self, full: &Bars, shown: usize) {
        self.touch();
        let mut bars = full.clone();
        bars.truncate(shown);
        self.bars = bars;
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
    }

    pub(crate) fn draw_replay_marker(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some((shown, total)) = self.replay() else {
            return;
        };
        let plot = frame.layout.plot;
        p.text(
            &self.locale.words.fill(
                words::REPLAY,
                &[("shown", &shown.to_string()), ("total", &total.to_string())],
            ),
            Point::new(plot.right() - 8.0, plot.y + 6.0),
            TextStyle {
                color: self.theme.accent,
                size: self.text_px(),
                align: Align::Right,
                baseline: Baseline::Top,
            },
        );
    }
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
