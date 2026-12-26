//! Plugins: features a chart is built with, each in a crate of its own. The chart calls a plugin
//! only at the places its hooks name, so one it does not have costs neither code nor time.

use std::any::{Any, TypeId};
use std::fmt;
use std::ops::BitOr;

use crate::chart::{Chart, Cursor, Frame, Key, Pointer, Response, Taken};
use crate::paint::Painter;

/// The places a plugin is called at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hooks(u32);

// The bits under it name methods, the ones from it on places to paint at
const FIRST_PLACE: u32 = 16;

impl Hooks {
    /// `Plugin::paint` at one place.
    pub const fn paint(place: Place) -> Self {
        Self(1 << (FIRST_PLACE + place as u32))
    }

    /// `Plugin::bars`.
    pub const BARS: Self = Self(1 << 1);

    /// `Plugin::range`.
    pub const RANGE: Self = Self(1 << 2);
    /// `Plugin::legend` and `Plugin::legend_rows`.
    pub const LEGEND: Self = Self(1 << 3);

    /// `Plugin::trade`.
    pub const TRADE: Self = Self(1 << 4);
    /// `Plugin::marks`, `hover`, `leave`, `press`, `drag`, `release` and `let_go`.
    pub const POINTER: Self = Self(1 << 5);
    /// `Plugin::key`, and `let_go` for Escape.
    pub const KEYS: Self = Self(1 << 6);
    /// `Plugin::tag_rows`.
    pub const TAGS: Self = Self(1 << 7);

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
    /// Over the drawings and the last price line.
    Lines,
    /// On the price axis, over the last price tag. Here the plugin that paints on top elsewhere
    /// comes first.
    Tags,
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

/// The order plugins stand in, whatever order they were added in; the same rank keeps the order
/// they were added in. A later one paints over an earlier one, and is the first to be offered a
/// press, a hover or a key.
pub mod rank {
    /// Shaded time ranges.
    pub const SESSIONS: u8 = 10;
    /// The volume profile.
    pub const VOLUME_PROFILE: u8 = 20;
    /// Lines of other symbols.
    pub const COMPARE: u8 = 30;
    /// Price alerts.
    pub const ALERTS: u8 = 80;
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

    /// Follows the market: the price of a trade and the one before it. Replay and bricks may
    /// stand between the market and the bars on the chart, which this never sees.
    fn trade(&mut self, chart: &mut Chart, before: f64, price: f64) {
        let _ = (chart, before, price);
    }

    /// Whether it has anything on the price pane a pointer can find. While nothing has, a hover
    /// skips the work of finding it.
    fn marks(&self, chart: &Chart) -> bool {
        let _ = chart;
        false
    }

    /// A mouse over the price pane with nothing pressed: the cursor when it is over something of
    /// the plugin, which then hides it from the plugins under it.
    fn hover(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        let _ = (chart, frame, p);
        None
    }

    /// The mouse went elsewhere, or over something of a plugin above.
    fn leave(&mut self, chart: &mut Chart) {
        let _ = chart;
    }

    /// A press on the price pane: `Some` when the plugin takes it. It gets the moves and the
    /// release that follow only after `Chart::hold`.
    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        let _ = (chart, frame, p);
        None
    }

    /// A move of the press it holds.
    fn drag(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Response {
        let _ = (chart, frame, p);
        Response::default()
    }

    /// The end of the press it holds; `cancelled` when the system took the pointer away.
    fn release(&mut self, chart: &mut Chart, p: &Pointer, cancelled: bool) -> Response {
        let _ = (chart, p, cancelled);
        Response::default()
    }

    /// Lets go of what it holds and takes back a move half done: a second finger turned the
    /// press into a pinch, or Escape was pressed.
    fn let_go(&mut self, chart: &mut Chart) {
        let _ = chart;
    }

    /// A key; `None` leaves it to the plugins under this one and then to the chart.
    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        let _ = (chart, key);
        None
    }

    /// Adds the rows of the price axis its tags take, so level tags step around them.
    fn tag_rows(&self, chart: &Chart, frame: &Frame, taken: &mut Taken) {
        let _ = (chart, frame, taken);
    }

    /// Paints what belongs at `place`, one of those among its hooks. `frame.layer` tells which part of the picture is wanted.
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
        if self.plugins.hooks.has(hook) {
            self.tell_all(hook, false, tell);
        }
    }

    /// `tell_plugins` from the one on top down.
    pub(crate) fn tell_from_top(
        &mut self,
        hook: Hooks,
        tell: &mut dyn FnMut(&mut dyn Plugin, &mut Self),
    ) {
        if self.plugins.hooks.has(hook) {
            self.tell_all(hook, true, tell);
        }
    }

    fn tell_all(
        &mut self,
        hook: Hooks,
        from_top: bool,
        tell: &mut dyn FnMut(&mut dyn Plugin, &mut Self),
    ) {
        let count = self.plugins.slots.len();
        for i in 0..count {
            let at = if from_top { count - 1 - i } else { i };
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
        for plugin in self.plugins.with(Hooks::paint(place)) {
            plugin.paint(self, frame, place, p);
        }
    }

    pub(crate) fn paint_plugin_tags(&self, frame: &Frame, p: &mut dyn Painter) {
        for plugin in self.plugins.with(Hooks::paint(Place::Tags)).rev() {
            plugin.paint(self, frame, Place::Tags, p);
        }
    }

    pub(crate) fn plugins_tag_rows(&self, frame: &Frame, taken: &mut Taken) {
        for plugin in self.plugins.with(Hooks::TAGS).rev() {
            plugin.tag_rows(self, frame, taken);
        }
    }

    pub(crate) fn trade_passed(&mut self, before: f64, price: f64) {
        self.tell_plugins(Hooks::TRADE, &mut |plugin, chart| {
            plugin.trade(chart, before, price);
        });
    }

    pub(crate) fn plugins_have_marks(&self) -> bool {
        self.plugins.with(Hooks::POINTER).any(|p| p.marks(self))
    }

    /// The cursor of the topmost plugin with something under the pointer; the ones under it hear
    /// that the pointer left.
    pub(crate) fn hover_plugins(&mut self, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        let mut found = None;
        self.tell_from_top(Hooks::POINTER, &mut |plugin, chart| {
            if found.is_some() {
                plugin.leave(chart);
            } else {
                found = plugin.hover(chart, frame, p);
            }
        });
        found
    }

    pub(crate) fn leave_plugins(&mut self) {
        self.tell_plugins(Hooks::POINTER, &mut |plugin, chart| plugin.leave(chart));
    }

    pub(crate) fn press_plugins(&mut self, frame: &Frame, p: &Pointer) -> Option<Response> {
        let mut taken = None;
        self.tell_from_top(Hooks::POINTER, &mut |plugin, chart| {
            if taken.is_none() {
                taken = plugin.press(chart, frame, p);
            }
        });
        taken
    }

    pub(crate) fn key_plugins(&mut self, key: &Key) -> Option<Response> {
        let mut taken = None;
        self.tell_from_top(Hooks::KEYS, &mut |plugin, chart| {
            if taken.is_none() {
                taken = plugin.key(chart, key);
            }
        });
        taken
    }

    pub(crate) fn plugins_let_go(&mut self) {
        self.tell_from_top(Hooks::POINTER, &mut |plugin, chart| plugin.let_go(chart));
    }

    /// Runs `tell` on the plugin that holds the press.
    pub(crate) fn tell_holder(
        &mut self,
        id: &str,
        tell: &mut dyn FnMut(&mut dyn Plugin, &mut Self) -> Response,
    ) -> Response {
        let named = |s: &Slot| s.plugin.as_deref().is_some_and(|p| p.id() == id);
        let Some(at) = self.plugins.slots.iter().position(named) else {
            return Response::default();
        };
        let Some(mut held) = self.lift(at) else {
            return Response::default();
        };
        let response = tell(&mut *held, self);
        self.put_back(at, held);
        response
    }
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
