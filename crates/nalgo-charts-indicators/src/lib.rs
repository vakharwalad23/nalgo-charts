//! Indicators over the bars and in panes of their own: the plugin that keeps, runs and draws
//! them, what an engine that computes them must offer, and the built-in ones. A plugin of
//! nalgo-charts.
//!
//! An indicator is a text an `IndicatorEngine` compiles. With the feature `lang` the indicator
//! language is linked in and is the engine a chart gets when its host names none.

mod built_in;
mod draw;
mod engine;
mod glide;
mod indicator;
#[cfg(feature = "lang")]
mod nsl;
mod plan;
mod rebuild;
mod values;

use std::sync::Arc;

use nalgo_charts_core::by_id::ById;
use nalgo_charts_core::chart::{Chart, Frame, SETTLE_PX, ValueTag};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Painter, Rgba};
use nalgo_charts_core::plugin::{Change, Hooks, Place, Plugin, joined, rank};
use nalgo_charts_core::time::Zone;

pub use built_in::{BUILT_INS, BuiltIn, built_in};
pub use engine::{Compiled, IndicatorEngine, IndicatorError, IndicatorRunner, NoEngine};
pub use indicator::{Indicator, Row};
#[cfg(feature = "lang")]
pub use nsl::{NslEngine, check};
pub use plan::{
    Background, Fill, Hline, LineStyle, Marker, MarkerAt, MarkerShape, Plan, Plot, PlotStyle,
};

/// Bars run again within one frame, over all indicators: about 2 ms in a browser. A chart of
/// no more bars than this runs at once.
const SLICE_BARS: usize = 400;
/// Top of the row of values in an indicator's own pane.
const PANE_TOP_PX: f64 = 4.0;

/// The engine a chart gets when its host names none: the indicator language, or none without it.
pub fn default_engine() -> Arc<dyn IndicatorEngine> {
    #[cfg(feature = "lang")]
    return Arc::new(NslEngine);
    #[cfg(not(feature = "lang"))]
    return Arc::new(NoEngine);
}

/// The indicators plugin.
#[derive(Debug)]
pub struct Indicators {
    engine: Arc<dyn IndicatorEngine>,
    list: ById<Indicator>,
    // Saved ones the engine did not take, which are saved again as they came
    refused: ById<Json>,
}

impl Default for Indicators {
    fn default() -> Self {
        Self::new(default_engine())
    }
}

/// What a chart with indicators can do. A chart without the plugin refuses every one.
pub trait IndicatorsChart {
    /// Adds or replaces an indicator by id, with its input values as a JSON object or empty, and
    /// runs it over the bars.
    fn set_indicator(&mut self, id: &str, text: &str, inputs: &str) -> Result<(), IndicatorError>;

    /// Removes an indicator; false when there is none of that id.
    fn remove_indicator(&mut self, id: &str) -> bool;

    /// Shows or hides an indicator, which then has no pane and no part in the price scale.
    fn set_indicator_visible(&mut self, id: &str, visible: bool) -> bool;

    /// Sets the user's colors by plot, `None` for the indicator's own.
    fn set_indicator_colors(&mut self, id: &str, colors: Vec<Option<Rgba>>) -> bool;

    /// Indicators by id.
    fn indicators(&self) -> impl Iterator<Item = (&str, &Indicator)>;
}

impl IndicatorsChart for Chart {
    fn set_indicator(&mut self, id: &str, text: &str, inputs: &str) -> Result<(), IndicatorError> {
        self.with_plugin(|held: &mut Indicators, chart| held.set(chart, id, text, inputs))
            .unwrap_or(Err(IndicatorError::Unavailable))
    }

    fn remove_indicator(&mut self, id: &str) -> bool {
        self.with_plugin(|held: &mut Indicators, chart| {
            chart.touch();
            held.refused.remove(id);
            held.list.remove(id).is_some()
        })
        .unwrap_or(false)
    }

    fn set_indicator_visible(&mut self, id: &str, visible: bool) -> bool {
        change(self, id, |indicator| indicator.visible = visible)
    }

    fn set_indicator_colors(&mut self, id: &str, colors: Vec<Option<Rgba>>) -> bool {
        change(self, id, |indicator| indicator.colors = colors)
    }

    fn indicators(&self) -> impl Iterator<Item = (&str, &Indicator)> {
        let held = self.plugin::<Indicators>();
        held.into_iter().flat_map(|held| held.list.iter())
    }
}

fn saved(id: &str, indicator: &Indicator) -> Json {
    let color = |c: &Option<Rgba>| Json::from(c.map(|c| c.to_string()));
    Json::object([
        ("id", id.into()),
        ("text", (*indicator.text).into()),
        ("inputs", (*indicator.inputs).into()),
        ("visible", Json::Bool(indicator.visible)),
        (
            "colors",
            Json::List(indicator.colors.iter().map(color).collect()),
        ),
    ])
}

fn change(chart: &mut Chart, id: &str, change: impl FnOnce(&mut Indicator)) -> bool {
    chart
        .with_plugin(|held: &mut Indicators, chart| {
            chart.touch();
            held.list.get_mut(id).map(change).is_some()
        })
        .unwrap_or(false)
}

impl Indicators {
    /// Indicators that run in `engine`.
    pub fn new(engine: Arc<dyn IndicatorEngine>) -> Self {
        Self {
            engine,
            list: ById::new(),
            refused: ById::new(),
        }
    }

    fn set(
        &mut self,
        chart: &mut Chart,
        id: &str,
        text: &str,
        inputs: &str,
    ) -> Result<(), IndicatorError> {
        chart.touch();
        let mut indicator =
            Indicator::compile(self.engine.as_ref(), text, chart.timeframe(), inputs)?;
        let (_, exchange) = chart.zones();
        if !chart.sessions().is_empty() || *exchange != Zone::UTC {
            indicator.set_sessions(chart.sessions(), exchange);
        }
        indicator.run(chart.bars());
        self.list.insert(id, indicator);
        self.refused.remove(id);
        Ok(())
    }

    // Runs them again after `added` older bars arrived or the sessions changed. A long chart that
    // steps its frames spreads the work over them, so nothing on screen halts.
    fn refresh(&mut self, chart: &Chart, added: usize) {
        let sliced = chart.smooths() && !chart.still() && chart.bars().len() > SLICE_BARS;
        for indicator in self.list.values_mut() {
            if sliced {
                indicator.rebuild(chart.bars(), added);
            } else {
                indicator.run(chart.bars());
            }
        }
    }

    // The ones over the bars
    fn over(&self) -> impl Iterator<Item = &Indicator> {
        self.list.values().filter(|i| i.visible && i.overlay())
    }

    fn in_pane(&self, frame: &Frame, pane: usize) -> Option<&Indicator> {
        let (id, _) = frame.layout.panes.get(pane)?;
        self.list.get(id)
    }
}

impl Plugin for Indicators {
    fn id(&self) -> &'static str {
        "indicators"
    }

    fn hooks(&self) -> Hooks {
        Hooks::BARS
            | Hooks::RANGE
            | Hooks::LEGEND
            | Hooks::MOTION
            | Hooks::PANES
            | Hooks::VALUES
            | Hooks::paint(Place::UnderVolume)
            | Hooks::paint(Place::OverBars)
            | Hooks::paint(Place::Pointer)
    }

    fn rank(&self) -> u8 {
        rank::INDICATORS
    }

    fn bars(&mut self, chart: &mut Chart, change: Change) {
        match change {
            Change::Loaded => {
                for indicator in self.list.values_mut() {
                    indicator.run(chart.bars());
                }
            }
            Change::Prepended(added) => self.refresh(chart, added),
            Change::Updated | Change::Opened => {
                for indicator in self.list.values_mut() {
                    indicator.sync(chart.bars());
                }
            }
            Change::Calendar => {
                for indicator in self.list.values_mut() {
                    indicator.set_sessions(chart.sessions(), chart.zones().1);
                }
                self.refresh(chart, 0);
            }
        }
    }

    fn range(
        &self,
        _: &Chart,
        _: (usize, usize),
        (from, to): (usize, usize),
    ) -> Option<(f64, f64)> {
        self.over()
            .fold(None, |all, ind| joined(all, ind.value_range(from, to)))
    }

    fn panes<'a>(&'a self, out: &mut Vec<&'a str>) {
        let own = self.list.iter().filter(|(_, i)| i.visible && !i.overlay());
        out.extend(own.map(|(id, _)| id));
    }

    fn pane_range(&self, pane: &str, (from, to): (usize, usize)) -> Option<(f64, f64)> {
        self.list.get(pane)?.value_range(from, to)
    }

    fn paint_pane(&self, chart: &Chart, frame: &Frame, pane: usize, p: &mut dyn Painter) {
        if let Some(ind) = self.in_pane(frame, pane)
            && let Some((_, rect)) = frame.layout.panes.get(pane)
            && let Some(scale) = frame.panes.get(pane)
        {
            draw::draw_backgrounds(chart, p, frame, ind, *rect);
            draw::draw_indicator(chart, p, frame, ind, scale, *rect);
        }
    }

    fn values<'a>(
        &'a self,
        chart: &Chart,
        frame: &Frame,
        pane: Option<usize>,
        out: &mut Vec<ValueTag<'a>>,
    ) {
        if !chart.look().labels.indicator_values {
            return;
        }
        let Some(at) = pane else {
            for ind in self.over() {
                values::value_tags(chart, ind, &frame.price, out);
            }
            return;
        };
        if let Some((ind, scale)) = self.in_pane(frame, at).zip(frame.panes.get(at)) {
            values::value_tags(chart, ind, scale, out);
        }
    }

    fn legend_rows(&self, chart: &Chart) -> usize {
        if chart.look().legend.indicators {
            self.over().count()
        } else {
            0
        }
    }

    fn legend(
        &self,
        chart: &Chart,
        frame: &Frame,
        index: usize,
        top: f64,
        p: &mut dyn Painter,
    ) -> f64 {
        if !chart.look().legend.indicators {
            return top;
        }
        self.over().fold(top, |y, ind| {
            values::draw_values(chart, p, ind, index, frame.layout.plot, y)
        })
    }

    // Takes the runs under way one slice further
    fn step(&mut self, chart: &mut Chart, _: f64) -> (bool, bool) {
        let mut budget = SLICE_BARS;
        let (mut shown, mut left) = (false, false);
        for indicator in self.list.values_mut() {
            if !indicator.rebuilding() {
                continue;
            }
            if budget > 0 {
                budget -= indicator.step_rebuild(chart.bars(), budget).min(budget);
                shown |= !indicator.rebuilding();
            }
            left |= indicator.rebuilding();
        }
        if shown {
            chart.touch_view();
        }
        (shown, left)
    }

    // Moves the newest row of each indicator toward the values of the last tick; a hidden one
    // and a replay land at once
    fn glide(&mut self, chart: &mut Chart, target: &Frame, k: f64) -> (bool, bool) {
        let bars = chart.bars();
        let forming = bars.closed() < bars.len() && !chart.still();
        let last = bars.len().checked_sub(1).filter(|_| forming);
        let panes = &target.layout.panes;
        let (mut redraw, mut moving) = (false, false);
        for (id, ind) in self.list.iter_mut() {
            let scale = if ind.overlay() {
                Some(&target.price)
            } else {
                let pane = panes.iter().position(|(p, _)| p == id);
                pane.and_then(|i| target.panes.get(i))
            };
            let Some(scale) = scale.filter(|_| ind.visible) else {
                ind.drop_glide();
                continue;
            };
            let far = |a: f64, b: f64| (scale.y_of(a) - scale.y_of(b)).abs() >= SETTLE_PX;
            let (moved, going) = ind.step_glide(last, k, far);
            redraw |= moved;
            moving |= going;
        }
        (redraw, moving)
    }

    fn land(&mut self, chart: &mut Chart) {
        for indicator in self.list.values_mut() {
            if indicator.rebuilding() {
                indicator.run(chart.bars());
            }
            indicator.drop_glide();
        }
    }

    fn save(&self) -> Json {
        let all = self.list.iter().map(|(id, indicator)| saved(id, indicator));
        Json::List(all.chain(self.refused.values().cloned()).collect())
    }

    // One the engine refuses, as when the language is not loaded yet, is kept for the next save
    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        chart.touch();
        self.list = ById::new();
        self.refused = ById::new();
        for one in state.list().unwrap_or_default() {
            let field = |name| one.get(name).and_then(Json::text);
            let (Some(id), Some(text)) = (field("id"), field("text")) else {
                continue;
            };
            if self
                .set(chart, id, text, field("inputs").unwrap_or_default())
                .is_err()
            {
                self.refused.insert(id, one.clone());
            }
            let Some(indicator) = self.list.get_mut(id) else {
                continue;
            };
            indicator.visible = one.get("visible").and_then(Json::bool).unwrap_or(true);
            let colors = one.get("colors").and_then(Json::list).unwrap_or_default();
            for (color, one) in indicator.colors.iter_mut().zip(colors) {
                *color = one.text().and_then(Rgba::parse);
            }
        }
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        let plot = frame.layout.plot;
        match place {
            Place::UnderVolume => {
                for ind in self.over() {
                    draw::draw_backgrounds(chart, p, frame, ind, plot);
                }
            }
            Place::OverBars => {
                for ind in self.over() {
                    draw::draw_indicator(chart, p, frame, ind, &frame.price, plot);
                }
            }
            _ => self.draw_pane_legends(chart, frame, p),
        }
    }
}

impl Indicators {
    fn draw_pane_legends(&self, chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
        if !chart.look().legend.indicators {
            return;
        }
        let Some(bar) = chart.legend_bar(frame) else {
            return;
        };
        for (id, rect) in &frame.layout.panes {
            if let Some(ind) = self.list.get(id)
                && rect.height >= chart.look().legend_row() + PANE_TOP_PX
            {
                values::draw_values(chart, p, ind, bar, *rect, rect.y + PANE_TOP_PX);
            }
        }
    }
}

#[cfg(test)]
#[cfg(feature = "lang")]
mod motion_tests;
#[cfg(test)]
#[cfg(feature = "lang")]
mod tests;
