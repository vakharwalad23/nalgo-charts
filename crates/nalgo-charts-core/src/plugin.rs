//! Plugins: features a chart is built with, each in a crate of its own. The chart calls a plugin
//! only at the places its hooks name, so one it does not have costs neither code nor time.

use std::any::{Any, TypeId};
use std::fmt;
use std::ops::BitOr;

use crate::chart::{Chart, Frame};
use crate::paint::Painter;

/// The places a plugin is called at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hooks(u32);

impl Hooks {
    /// `Plugin::paint`.
    pub const PAINT: Self = Self(1);
    /// `Plugin::bars`.
    pub const BARS: Self = Self(1 << 1);

    /// `Plugin::range`.
    pub const RANGE: Self = Self(1 << 2);
    /// `Plugin::legend` and `Plugin::legend_rows`.
    pub const LEGEND: Self = Self(1 << 3);

    /// Whether every hook of `other` is among these.
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Hooks {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Where in the picture a plugin paints, from the back to the front. What the chart draws itself
/// lies between them: the volume after `UnderVolume`, the bars after `UnderBars`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Over the grid and under the volume.
    UnderVolume,
    /// Over the volume and under the bars.
    UnderBars,
    /// Over the bars.
    OverBars,
}

/// What became of the bars a chart shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Other bars, or the same ones measured anew.
    Loaded,
    /// This many older bars came in front.
    Prepended(usize),
    /// The newest bar moved.
    Updated,
    /// A bar opened after the newest one.
    Opened,
}

/// The order plugins stand in, whatever order they were added in; the same place keeps the order
/// they were added in. A later one paints over an earlier one.
pub mod rank {
    /// Shaded time ranges.
    pub const SESSIONS: u8 = 10;
    /// The volume profile.
    pub const VOLUME_PROFILE: u8 = 20;
    /// Lines of other symbols.
    pub const COMPARE: u8 = 30;
    /// A plugin that names no place of its own.
    pub const LAST: u8 = 255;
}

/// A feature of a chart. Every method has an empty default; `hooks` names the ones to call.
///
/// A plugin gets the whole chart and may call anything on it. It is not in the chart while one of
/// its own methods that change it runs, so the chart does not find it then.
pub trait Plugin: Any + Send + Sync {
    /// The name its saved state and its events go under.
    fn id(&self) -> &'static str;

    /// The methods to call, asked once when the plugin is added.
    fn hooks(&self) -> Hooks;

    /// Where it stands among the plugins, one of `rank`.
    fn rank(&self) -> u8 {
        rank::LAST
    }

    /// Follows the bars on the chart, which have already changed. An `Updated` comes with every
    /// trade and must not allocate.
    fn bars(&mut self, chart: &mut Chart, change: Change) {
        let _ = (chart, change);
    }

    /// The lowest and highest price it draws over the bars of `span`, which the price scale makes
    /// room for. `visible` holds every bar on screen: a scale fits the closed bars and the
    /// forming one apart.
    fn range(
        &self,
        chart: &Chart,
        visible: (usize, usize),
        span: (usize, usize),
    ) -> Option<(f64, f64)> {
        let _ = (chart, visible, span);
        None
    }

    /// How many rows it has in the legend of the price pane at most.
    fn legend_rows(&self, chart: &Chart) -> usize {
        let _ = chart;
        0
    }

    /// Draws its rows of that legend for the bar at `index`, from `top` down; the next free row.
    /// The plugin that paints on top comes first.
    fn legend(
        &self,
        chart: &Chart,
        frame: &Frame,
        index: usize,
        top: f64,
        p: &mut dyn Painter,
    ) -> f64 {
        let _ = (chart, frame, index, p);
        top
    }

    /// Paints what belongs at `place`. `frame.layer` tells which part of the picture is wanted.
    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        let _ = (chart, frame, place, p);
    }
}

struct Slot {
    kind: TypeId,
    rank: u8,
    hooks: Hooks,
    // Empty only while one of the plugin's own methods runs
    plugin: Option<Box<dyn Plugin>>,
}

// By name: the plugins' own formatters would be code in every build
impl fmt::Debug for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.plugin.as_deref().map_or("in use", |p| p.id()))
    }
}

/// The plugins of a chart, in order.
#[derive(Debug, Default)]
pub(crate) struct Plugins {
    slots: Vec<Slot>,
    // The hooks of all of them, so what no plugin wants costs one test
    hooks: Hooks,
}

impl Plugins {
    fn with(&self, hook: Hooks) -> impl DoubleEndedIterator<Item = &dyn Plugin> {
        let slots = if self.hooks.has(hook) {
            self.slots.as_slice()
        } else {
            &[]
        };
        slots
            .iter()
            .filter(move |s| s.hooks.has(hook))
            .filter_map(|s| s.plugin.as_deref())
    }
}

/// The range that holds both.
pub fn joined(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> Option<(f64, f64)> {
    match (a, b) {
        (Some((lo, hi)), Some((low, high))) => Some((lo.min(low), hi.max(high))),
        (one, other) => one.or(other),
    }
}

// Compiled once: the generic methods of the chart only name the type
impl Plugins {
    fn add(&mut self, slot: Slot) {
        self.slots.retain(|s| s.kind != slot.kind);
        let at = self.slots.partition_point(|s| s.rank <= slot.rank);
        self.slots.insert(at, slot);
        self.hooks = self
            .slots
            .iter()
            .fold(Hooks::default(), |all, s| all | s.hooks);
    }

    fn find(&self, kind: TypeId) -> Option<usize> {
        self.slots.iter().position(|s| s.kind == kind)
    }
}

impl Chart {
    /// Adds a plugin; one of the same type takes the place of the earlier one.
    #[must_use]
    pub fn with<P: Plugin>(mut self, plugin: P) -> Self {
        self.plugins.add(Slot {
            kind: TypeId::of::<P>(),
            rank: plugin.rank(),
            hooks: plugin.hooks(),
            plugin: Some(Box::new(plugin)),
        });
        self
    }

    /// The plugin of a type, to read it.
    pub fn plugin<P: Plugin>(&self) -> Option<&P> {
        let slot = self
            .plugins
            .slots
            .get(self.plugins.find(TypeId::of::<P>())?)?;
        (slot.plugin.as_deref()? as &dyn Any).downcast_ref()
    }

    /// Runs `change` on the plugin of a type together with the chart; `None` without it.
    pub fn with_plugin<P: Plugin, R>(
        &mut self,
        change: impl FnOnce(&mut P, &mut Self) -> R,
    ) -> Option<R> {
        let at = self.plugins.find(TypeId::of::<P>())?;
        let mut held = self.lift(at)?;
        let plugin = (&mut *held as &mut dyn Any).downcast_mut();
        let out = plugin.map(|p| change(p, self));
        self.put_back(at, held);
        out
    }

    fn lift(&mut self, at: usize) -> Option<Box<dyn Plugin>> {
        self.plugins.slots.get_mut(at)?.plugin.take()
    }

    fn put_back(&mut self, at: usize, plugin: Box<dyn Plugin>) {
        if let Some(slot) = self.plugins.slots.get_mut(at) {
            slot.plugin = Some(plugin);
        }
    }

    /// Calls every plugin that wants `hook`, in order, each lifted out of the chart meanwhile.
    pub(crate) fn tell_plugins(
        &mut self,
        hook: Hooks,
        tell: &mut dyn FnMut(&mut dyn Plugin, &mut Self),
    ) {
        if !self.plugins.hooks.has(hook) {
            return;
        }
        for at in 0..self.plugins.slots.len() {
            let wants = self
                .plugins
                .slots
                .get(at)
                .is_some_and(|s| s.hooks.has(hook));
            if let Some(mut held) = wants.then(|| self.lift(at)).flatten() {
                tell(&mut *held, self);
                self.put_back(at, held);
            }
        }
    }

    pub(crate) fn plugins_range(
        &self,
        visible: (usize, usize),
        span: (usize, usize),
    ) -> Option<(f64, f64)> {
        self.plugins.with(Hooks::RANGE).fold(None, |r, plugin| {
            joined(r, plugin.range(self, visible, span))
        })
    }

    pub(crate) fn plugins_legend_rows(&self) -> usize {
        let plugins = self.plugins.with(Hooks::LEGEND);
        plugins.map(|plugin| plugin.legend_rows(self)).sum()
    }

    pub(crate) fn plugins_legend(
        &self,
        frame: &Frame,
        index: usize,
        top: f64,
        p: &mut dyn Painter,
    ) -> f64 {
        let plugins = self.plugins.with(Hooks::LEGEND).rev();
        plugins.fold(top, |y, plugin| plugin.legend(self, frame, index, y, p))
    }

    pub(crate) fn paint_plugins(&self, frame: &Frame, place: Place, p: &mut dyn Painter) {
        for plugin in self.plugins.with(Hooks::PAINT) {
            plugin.paint(self, frame, place, p);
        }
    }
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
