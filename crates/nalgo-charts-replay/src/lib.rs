//! Bar replay: the bars after a past point are hidden and come back one by one, with
//! indicators following as if the bars closed live. The host steps on its own timer, and trades
//! wait behind the replay until it ends. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_replay::{Replay, ReplayChart};
//!
//! let mut chart = Chart::new("1m", 60_000).with(Replay::default());
//! for minute in 0..10 {
//!     chart.tick(minute * 60_000, 100.0, 1.0);
//! }
//! assert!(chart.start_replay(4 * 60_000));
//! assert_eq!(chart.replay(), Some((5, 10)));
//! chart.replay_step();
//! assert_eq!(chart.bars().len(), 6);
//! ```

use nalgo_charts_core::bars::{Bar, Bars, TickEffect};
use nalgo_charts_core::chart::{Chart, ChartEvent, Cursor, Frame, Key, Pointer, Response};
use nalgo_charts_core::locale::words;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, TextStyle};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, rank};

const ID: &str = "replay";
// A narrower plot has no room beside the legend, so the text stands below it
const BESIDE_LEGEND_PX: f64 = 640.0;

/// The full bars kept aside while replay shows the first `shown` of them.
#[derive(Clone, Debug)]
struct Past {
    full: Bars,
    shown: usize,
}

impl Past {
    // Bars filled in before the replay point move its count, never the bar it stands on
    fn catch_up(&mut self, fresh: Vec<Bar>, last_forming: bool) -> bool {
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

/// The replay plugin.
#[derive(Clone, Debug, Default)]
pub struct Replay {
    past: Option<Past>,
    // The next press on the price pane starts a replay there
    pick: bool,
}

/// What a chart with replay can do. A chart without the plugin never replays.
pub trait ReplayChart {
    /// Starts replay, or moves its point, at the last bar opened at or before `at_ms` (the
    /// first bar when all are later). False without bars.
    fn start_replay(&mut self, at_ms: i64) -> bool;

    /// Shows the next bar as a closed bar; stepping onto the last bar ends replay. False when
    /// not replaying.
    fn replay_step(&mut self) -> bool;

    /// Hides the newest shown bar; false when not replaying or one bar is left.
    fn replay_back(&mut self) -> bool;

    /// Ends replay and shows every bar again, the live one included.
    fn stop_replay(&mut self) -> bool;

    /// Bars shown and bars in all while replaying.
    fn replay(&self) -> Option<(usize, usize)>;

    /// Turns pick mode on or off: the next press on the price pane starts replay there. The chart
    /// then raises `ChartEvent::Changed("replay")`.
    fn set_replay_pick(&mut self, on: bool);

    /// Whether the next press starts replay.
    fn replay_pick(&self) -> bool;
}

impl ReplayChart for Chart {
    fn start_replay(&mut self, at_ms: i64) -> bool {
        self.with_plugin(|replay: &mut Replay, chart| replay.start(chart, at_ms))
            .unwrap_or(false)
    }

    fn replay_step(&mut self) -> bool {
        self.with_plugin(Replay::step).unwrap_or(false)
    }

    fn replay_back(&mut self) -> bool {
        self.with_plugin(Replay::back).unwrap_or(false)
    }

    fn stop_replay(&mut self) -> bool {
        self.with_plugin(Replay::stop).unwrap_or(false)
    }

    fn replay(&self) -> Option<(usize, usize)> {
        let past = self.plugin::<Replay>()?.past.as_ref()?;
        Some((past.shown, past.full.len()))
    }

    fn set_replay_pick(&mut self, on: bool) {
        self.with_plugin(|replay: &mut Replay, chart| {
            chart.touch();
            replay.pick = on;
        });
    }

    fn replay_pick(&self) -> bool {
        self.plugin::<Replay>().is_some_and(|r| r.pick)
    }
}

impl Replay {
    fn start(&mut self, chart: &mut Chart, at_ms: i64) -> bool {
        let full = match self.past.take() {
            Some(past) => past.full,
            None => chart.bars().clone(),
        };
        if full.is_empty() {
            return false;
        }
        let shown = full
            .as_slice()
            .partition_point(|b| b.time <= at_ms)
            .clamp(1, full.len());
        self.show(chart, Past { full, shown });
        chart.reset_view();
        true
    }

    fn step(&mut self, chart: &mut Chart) -> bool {
        let Some(past) = &mut self.past else {
            return false;
        };
        if past.shown + 1 >= past.full.len() {
            return self.stop(chart);
        }
        let Some(&bar) = past.full.get(past.shown) else {
            return false;
        };
        past.shown += 1;
        chart.show_next(bar);
        true
    }

    fn back(&mut self, chart: &mut Chart) -> bool {
        let Some(past) = self.past.take_if(|p| p.shown > 1) else {
            return false;
        };
        let shown = past.shown - 1;
        self.show(chart, Past { shown, ..past });
        true
    }

    // Trades and older bars met during a replay on bricks went behind the bricks
    fn stop(&mut self, chart: &mut Chart) -> bool {
        let full = self.give_back(chart);
        let stopped = full.is_some();
        if stopped {
            chart.settle_again(full);
        }
        stopped
    }

    fn show(&mut self, chart: &mut Chart, past: Past) {
        let mut bars = past.full.clone();
        bars.truncate(past.shown);
        self.past = Some(past);
        chart.set_still(true);
        chart.show(bars);
    }

    fn pick(&mut self, chart: &mut Chart, frame: &Frame, at: Point) -> Response {
        self.pick = false;
        let index = chart.bar_at(frame, at.x);
        let last = chart.bars().len().saturating_sub(1);
        let bar = usize::try_from(index.max(0)).map_or(last, |i| i.min(last));
        match chart.bars().get(bar).map(|b| b.time) {
            Some(time) if self.start(chart, time) => Response::with(ChartEvent::Changed(ID)),
            _ => Response::redraw(),
        }
    }
}

impl Plugin for Replay {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        Hooks::DATA | Hooks::KEYS | Hooks::POINTER | Hooks::paint(Place::Pointer)
    }

    fn rank(&self) -> u8 {
        rank::REPLAY
    }

    fn held(&self) -> Option<&Bars> {
        self.past.as_ref().map(|p| &p.full)
    }

    fn held_mut(&mut self) -> Option<&mut Bars> {
        self.past.as_mut().map(|p| &mut p.full)
    }

    fn give_back(&mut self, chart: &mut Chart) -> Option<Bars> {
        let past = self.past.take()?;
        chart.set_still(false);
        Some(past.full)
    }

    // The live bar is hidden; the trade waits in the full bars
    fn ticked(&mut self, _: &mut Chart, _: TickEffect, _: bool) -> TickEffect {
        TickEffect::Ignored
    }

    fn prepended(&mut self, chart: &mut Chart, added: usize, _: bool) -> usize {
        let Some(past) = &mut self.past else {
            return 0;
        };
        past.shown += added;
        let older = past.full.as_slice().get(..added).unwrap_or_default();
        chart.add_older(older.to_vec())
    }

    fn catch_up(
        &mut self,
        chart: &mut Chart,
        fresh: Vec<Bar>,
        last_forming: bool,
        _: bool,
    ) -> bool {
        let Some(mut past) = self.past.take() else {
            return false;
        };
        let caught = past.catch_up(fresh, last_forming);
        if caught {
            chart.stay(|chart| self.show(chart, past));
        } else {
            self.past = Some(past);
        }
        caught
    }

    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        self.pick.then(|| self.pick(chart, frame, p.at))
    }

    fn hover(&mut self, _: &mut Chart, _: &Frame, _: &Pointer) -> Option<Cursor> {
        self.pick.then_some(Cursor::Cross)
    }

    // Escape ends a replay only once nothing else is in hand
    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        let m = key.modifiers;
        let shift = m.shift && !m.alt && !m.ctrl && !m.meta && self.past.is_some();
        match key.code.as_str() {
            "ArrowRight" if shift => self.step(chart),
            "ArrowLeft" if shift => self.back(chart),
            "Escape" if self.pick => {
                self.pick = false;
                true
            }
            "Escape" if self.past.is_some() && !chart.busy() => self.stop(chart),
            _ => return None,
        };
        Some(Response::redraw())
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        let Some(past) = &self.past else {
            return;
        };
        let (shown, total) = (past.shown, past.full.len());
        let plot = frame.layout.plot;
        let y = if plot.width < BESIDE_LEGEND_PX {
            chart.legend_end(plot)
        } else {
            plot.y + 6.0
        };
        p.text(
            &chart.locale().words.fill(
                words::REPLAY,
                &[("shown", &shown.to_string()), ("total", &total.to_string())],
            ),
            Point::new(plot.right() - 8.0, y),
            TextStyle {
                color: chart.theme.accent,
                size: chart.text_px(),
                align: Align::Right,
                baseline: Baseline::Top,
            },
        );
    }
}

#[cfg(test)]
mod tests;
