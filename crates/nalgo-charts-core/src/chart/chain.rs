//! How bars reach the chart: loads, older pages, trades and fresh copies go to the market's bars,
//! and plugins that show other bars in their place, such as bricks or a replay, stand between.

use super::{Chart, ChartType};
use crate::bars::{Bar, Bars, TickEffect};
use crate::heikin_ashi::{heikin_ashi, sync};
use crate::plugin::{Change, Hooks};

impl Chart {
    /// Runs what follows the bars again after they are replaced.
    pub(super) fn rerun(&mut self) {
        self.bars_changed(Change::Loaded);
    }

    /// Tells the plugins that follow the bars what became of them.
    pub(super) fn bars_changed(&mut self, change: Change) {
        self.tell_plugins(Hooks::BARS, &mut |plugin, chart| plugin.bars(chart, change));
    }

    /// Replaces the bars, as after a load or a timeframe change, and fits the view.
    pub fn load(&mut self, bars: Vec<Bar>, last_forming: bool) {
        self.history_asked = false;
        self.prepended = 0;
        if let Some(market) = self.take_market() {
            self.bars = market;
        }
        self.bars.load(bars, last_forming);
        self.settle_again(None);
    }

    /// Ends every stand-in, takes the market's bars back (from `aside` when no other plugin holds
    /// them) and shows them anew.
    pub fn settle_again(&mut self, aside: Option<Bars>) {
        let market = self.take_market().or(aside);
        let market = market.unwrap_or_else(|| std::mem::replace(&mut self.bars, Bars::new(1)));
        let bars = self.chained(market);
        self.show(bars);
        self.land_view();
    }

    /// Shows other bars, leaving the view.
    pub fn show(&mut self, bars: Bars) {
        self.touch();
        self.bars = bars;
        self.heikin_ashi = heikin_ashi(self.bars.as_slice());
        self.bars_changed(Change::Loaded);
    }

    /// Shows a longer or shorter run of the same bars with the last one forming, moving on like
    /// an opened bar for each one more.
    pub fn show_grown(&mut self, bars: Vec<Bar>) {
        self.touch_view();
        self.show_run(bars, true);
    }

    /// Replaces the bars with a run that holds more older ones; answers how many more.
    pub fn show_older(&mut self, bars: Vec<Bar>) -> usize {
        self.show_run(bars, false)
    }

    fn show_run(&mut self, bars: Vec<Bar>, newer: bool) -> usize {
        let (home, count) = (self.view.at_home(), self.bars.len());
        self.bars.load(bars, true);
        self.heikin_ashi = heikin_ashi(self.bars.as_slice());
        let more = self.bars.len().saturating_sub(count);
        if newer {
            for _ in 0..more {
                self.view.on_bar_added();
                self.motion_on_open(home);
            }
        }
        self.bars_changed(Change::Loaded);
        more
    }

    /// Moves the forming bar.
    pub fn show_last(&mut self, bar: Bar) {
        self.bars.replace_last(bar);
        sync(&mut self.heikin_ashi, self.bars.as_slice());
        self.touch_top();
        self.bars_changed(Change::Updated);
    }

    /// Adds a closed bar after the newest one.
    pub fn show_next(&mut self, bar: Bar) {
        self.touch();
        if self.bars.push_closed(bar) {
            sync(&mut self.heikin_ashi, self.bars.as_slice());
            self.view.on_bar_added();
            self.bars_changed(Change::Opened);
        }
    }

    /// Adds older bars in front of the ones shown; answers how many were new.
    pub fn add_older(&mut self, older: Vec<Bar>) -> usize {
        let added = self.bars.prepend(older);
        if added > 0 {
            self.heikin_ashi = heikin_ashi(self.bars.as_slice());
            self.bars_changed(Change::Prepended(added));
        }
        added
    }

    /// Adds older bars at the start, keeping what is on screen in place.
    pub fn prepend(&mut self, older: Vec<Bar>) -> usize {
        self.touch_view();
        let added = match self.holder() {
            Some((at, covered)) => self.tell_data(at, |plugin, chart| {
                let added = plugin.held_mut().map_or(0, |bars| bars.prepend(older));
                plugin.prepended(chart, added, covered)
            }),
            None => self.add_older(older),
        };
        self.prepended += added;
        self.history_asked = false;
        added
    }

    /// Applies a trade from the stream.
    pub fn tick(&mut self, at_ms: i64, price: f64, volume: f64) -> TickEffect {
        if let Some((at, covered)) = self.holder() {
            return self.tell_data(at, |plugin, chart| {
                let Some(bars) = plugin.held_mut() else {
                    return TickEffect::Ignored;
                };
                let before = bars.last().map(|b| b.close);
                let effect = bars.tick(at_ms, price, volume);
                if effect == TickEffect::Ignored {
                    return effect;
                }
                if let Some(before) = before {
                    chart.trade_passed(before, price);
                }
                plugin.ticked(chart, effect, covered)
            });
        }
        let before = self.bars.last().map(|b| b.close);
        let effect = self.bars.tick(at_ms, price, volume);
        if effect == TickEffect::Ignored {
            return effect;
        }
        if let Some(before) = before {
            self.trade_passed(before, price);
        }
        sync(&mut self.heikin_ashi, self.bars.as_slice());
        if effect == TickEffect::Updated {
            // Only the forming bar moved: the live layer, not the base
            self.touch_top();
            self.bars_changed(Change::Updated);
        } else {
            self.touch_view();
            let home = self.view.at_home();
            self.view.on_bar_added();
            self.motion_on_open(home);
            self.bars_changed(Change::Opened);
        }
        effect
    }

    /// The bars the ticks build, also behind a plugin that shows others.
    pub fn market_bars(&self) -> &Bars {
        let held = self.holder().and_then(|(at, _)| self.held_bars(at));
        held.unwrap_or(&self.bars)
    }

    /// Open time of the bar the ticks build.
    pub fn live_bar_time(&self) -> Option<i64> {
        self.market_bars().last().map(|b| b.time)
    }

    /// Sets how many trades the forming bar holds, on a chart whose bars count them (`100t`); a
    /// loaded bar is taken to hold one.
    pub fn set_trades(&mut self, trades: u32) {
        match self.holder() {
            Some((at, _)) => self.tell_data(at, |plugin, _| {
                if let Some(bars) = plugin.held_mut() {
                    bars.set_trades(trades);
                }
            }),
            None => self.bars.set_trades(trades),
        }
    }

    /// Sets the running session's open time so live bars line up with the exchange open.
    pub fn set_session_open(&mut self, open_ms: Option<i64>) {
        self.touch();
        self.bars.set_session_open(open_ms);
        self.each_held(&mut |bars| bars.set_session_open(open_ms));
    }

    /// Sets how the price series is drawn. Renko shows bricks in place of the bars and any other
    /// type the bars themselves; false for Renko without its plugin.
    pub fn set_chart_type(&mut self, kind: ChartType) -> bool {
        let was = self.settings.chart_type;
        if kind == ChartType::Renko && !self.draws_bricks() {
            return false;
        }
        self.settings.chart_type = kind;
        if (was == ChartType::Renko) != (kind == ChartType::Renko) {
            self.settle_again(None);
        }
        true
    }

    /// Holds every glide still, as while past bars replay, or lets them run again.
    pub fn set_still(&mut self, on: bool) {
        self.still = on;
    }

    /// Whether nothing glides, as while past bars replay.
    pub fn still(&self) -> bool {
        self.still
    }
}
