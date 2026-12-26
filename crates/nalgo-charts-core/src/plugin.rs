//! Plugins: features a chart is built with, each in a crate of its own. The chart calls a plugin
//! only at the places its hooks name, so one it does not have costs neither code nor time.

use std::any::Any;
use std::fmt::Debug;
use std::ops::BitOr;

use crate::chart::{Chart, Frame};
use crate::paint::Painter;

/// The places a plugin is called at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hooks(u32);

impl Hooks {
    /// `Plugin::paint`.
    pub const PAINT: Self = Self(1);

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
/// lies between them: the volume before `UnderBars`, the bars after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Over the volume and under the bars.
    UnderBars,
}

/// The order plugins stand in, whatever order they were added in; the same place keeps the order
/// they were added in. A later one paints over an earlier one.
pub mod rank {
    /// The volume profile.
    pub const VOLUME_PROFILE: u8 = 20;
    /// A plugin that names no place of its own.
    pub const LAST: u8 = 255;
}

/// A feature of a chart. Every method has an empty default; `hooks` names the ones to call.
///
/// A plugin gets the whole chart and may call anything on it. It is not in the chart while one of
/// its own methods that change it runs, so the chart does not find it then.
pub trait Plugin: Any + Debug + Send + Sync {
    /// The name its saved state and its events go under.
    fn id(&self) -> &'static str;

    /// The methods to call, asked once when the plugin is added.
    fn hooks(&self) -> Hooks;

    /// Where it stands among the plugins, one of `rank`.
    fn rank(&self) -> u8 {
        rank::LAST
    }

    /// Paints what belongs at `place`. `frame.layer` tells which part of the picture is wanted.
    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        let _ = (chart, frame, place, p);
    }
}

// Empty only while one of the plugin's own methods runs
#[derive(Debug)]
struct Slot {
    rank: u8,
    hooks: Hooks,
    plugin: Option<Box<dyn Plugin>>,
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

impl Chart {
    /// Adds a plugin; one of the same type takes the place of the earlier one.
    #[must_use]
    pub fn with(mut self, plugin: impl Plugin) -> Self {
        let slot = Slot {
            rank: plugin.rank(),
            hooks: plugin.hooks(),
            plugin: Some(Box::new(plugin)),
        };
        let kind = |s: &Slot| s.plugin.as_deref().map(|p| p.type_id());
        let slots = &mut self.plugins.slots;
        slots.retain(|s| kind(s) != kind(&slot));
        let at = slots.partition_point(|s| s.rank <= slot.rank);
        slots.insert(at, slot);
        self.plugins.hooks = slots.iter().fold(Hooks::default(), |all, s| all | s.hooks);
        self
    }

    /// The plugin of a type, to read it.
    pub fn plugin<P: Plugin>(&self) -> Option<&P> {
        self.plugins
            .slots
            .iter()
            .find_map(|s| (s.plugin.as_deref()? as &dyn Any).downcast_ref())
    }

    /// Runs `change` on the plugin of a type together with the chart; `None` without it.
    pub fn with_plugin<P: Plugin, R>(
        &mut self,
        change: impl FnOnce(&mut P, &mut Self) -> R,
    ) -> Option<R> {
        let at = self.plugins.slots.iter().position(|s| {
            s.plugin
                .as_deref()
                .is_some_and(|p| (p as &dyn Any).is::<P>())
        })?;
        let mut held = self.plugins.slots.get_mut(at)?.plugin.take()?;
        let out = (&mut *held as &mut dyn Any)
            .downcast_mut()
            .map(|p| change(p, self));
        if let Some(slot) = self.plugins.slots.get_mut(at) {
            slot.plugin = Some(held);
        }
        out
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
