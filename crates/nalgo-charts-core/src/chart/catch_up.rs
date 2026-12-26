//! Taking the newest bars again after trades were missed, without moving what is on screen.

use super::Chart;
use crate::bars::Bar;

impl Chart {
    /// Replaces the newest stretch of bars with a fresh copy that `fresh` holds, as after a lost
    /// connection. Older bars, the zoom, the pan and a replay point stay. False, with nothing
    /// changed, when `fresh` does not reach back to the bars held: the host loads instead. With
    /// closed bars alone the forming bar stays as the ticks built it.
    pub fn catch_up(&mut self, fresh: Vec<Bar>, last_forming: bool) -> bool {
        if let Some(renko) = &mut self.renko {
            if !renko.source.catch_up(fresh, last_forming) {
                return false;
            }
            // Replay shows past bricks; the fresh bars wait behind it
            if self.replay.is_none() {
                let (view, manual, held) = (self.view, self.manual, self.held());
                self.settle_series(None);
                self.keep_place(view, held);
                self.manual = manual;
            }
            return true;
        }
        let held = self.held();
        if let Some(mut replay) = self.replay.take() {
            let caught = replay.catch_up(fresh, last_forming);
            if caught {
                self.show_first(&replay.full, replay.shown);
                self.keep_place(self.view, held);
            }
            self.replay = Some(replay);
            return caught;
        }
        let live = self.bars.last().map(|b| b.time);
        let past = fresh.iter().map(|b| b.time).max() < live;
        if !self.bars.catch_up(fresh, last_forming) {
            return false;
        }
        if past {
            // A copy of closed bars alone ends no pan, zoom or glide under way
            self.touch_view();
        } else {
            self.touch();
            self.stop_flow();
        }
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
        self.keep_place(self.view, held);
        true
    }

    // The first bar's time and the count of bars
    fn held(&self) -> (i64, usize) {
        (
            self.bars.get(0).map_or(i64::MIN, |b| b.time),
            self.bars.len(),
        )
    }

    // Puts `view`, taken over the bars in `held`, back over the bars held now. The view counts
    // from the newest bar, so bars added before the first one do not move it.
    fn keep_place(&mut self, view: crate::view::View, (first, count): (i64, usize)) {
        let older = self.bars.as_slice().partition_point(|b| b.time < first);
        self.view = view;
        self.view
            .on_bars_added((self.bars.len() - older) as f64 - count as f64);
    }
}
