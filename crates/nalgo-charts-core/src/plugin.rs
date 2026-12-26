//! Plugins: features a chart is built with, each in a crate of its own. The chart calls a plugin
//! only at the places its hooks name, so one it does not have costs neither code nor time.

use std::any::{Any, TypeId};
use std::fmt;
use std::ops::BitOr;

use crate::bars::{Bar, Bars, TickEffect};
use crate::chart::{Chart, ChartEvent, Cursor, Frame, Key, Pointer, Response, Taken, ValueTag};
use crate::json::Json;
use crate::paint::{Painter, Point};
use crate::scale::ScaleMode;

/// The places a plugin is called at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hooks(u32);

// The bits under it name methods, the ones from it on places to paint at
const FIRST_PLACE: u32 = 16;

impl Hooks {
    /// `Plugin::bars`.
    pub const BARS: Self = Self(1 << 1);
    /// `Plugin::range`.
    pub const RANGE: Self = Self(1 << 2);
    /// `Plugin::legend` and `Plugin::legend_rows`.
    pub const LEGEND: Self = Self(1 << 3);
    /// `Plugin::trade`.
    pub const TRADE: Self = Self(1 << 4);
    /// `Plugin::marks`, `hover`, `leave`, `press`, `drag`, `release`, `let_go`, `aim` and `busy`.
    pub const POINTER: Self = Self(1 << 5);
    /// `Plugin::key`, and `let_go` for Escape.
    pub const KEYS: Self = Self(1 << 6);
    /// `Plugin::tag_rows`.
    pub const TAGS: Self = Self(1 << 7);
    /// `Plugin::held`, `held_mut`, `give_back`, `take`, `ticked`, `prepended` and `catch_up`.
    pub const DATA: Self = Self(1 << 8);
    /// `Plugin::levels`.
    pub const LEVELS: Self = Self(1 << 9);
    /// `Plugin::click` and `takes_clicks`.
    pub const CLICK: Self = Self(1 << 10);
    /// `Plugin::deselect`.
    pub const SELECT: Self = Self(1 << 11);
    /// `Plugin::step`, `glide` and `land`.
    pub const MOTION: Self = Self(1 << 12);
    /// `Plugin::panes`, `pane_range` and `paint_pane`.
    pub const PANES: Self = Self(1 << 13);
    /// `Plugin::values`.
    pub const VALUES: Self = Self(1 << 14);

    /// `Plugin::paint` at one place.
    pub const fn paint(place: Place) -> Self {
        Self(1 << (FIRST_PLACE + place as u32))
    }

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
    /// The bars themselves, when the chart type is Renko.
    Bricks,
    /// Over the bars.
    OverBars,
    /// Over what is drawn with the bars, among the drawings.
    Overlay,
    /// Over the drawings and under the last price line and the other levels.
    BelowLines,
    /// Over the drawings and the last price line.
    Lines,
    /// On the axes, under every other tag.
    LowTags,
    /// On the price axis, over the last price tag. Here the plugin that paints on top elsewhere
    /// comes first.
    Tags,
    /// Over everything, with the crosshair and the legend.
    Pointer,
}

/// What a plugin does with the crosshair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aim {
    /// Nothing.
    #[default]
    No,
    /// It places something there, so a finger shows it as a mouse does.
    Place,
    /// It places something there and paints a preview of it, so the picture changes with it.
    Preview,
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
    /// The trading sessions or the exchange's clock changed; the bars are the same.
    Calendar,
}

/// The order plugins stand in, whatever order they were added in; the same rank keeps the order
/// they were added in. A later one paints over an earlier one, and is the first to be offered a
/// press, a hover or a key.
pub mod rank {
    /// Bricks in place of bars, the first to get the bars.
    pub const RENKO: u8 = 0;
    /// Shaded time ranges.
    pub const SESSIONS: u8 = 10;
    /// The volume profile.
    pub const VOLUME_PROFILE: u8 = 20;
    /// Lines of other symbols.
    pub const COMPARE: u8 = 30;
    /// Indicators.
    pub const INDICATORS: u8 = 40;
    /// Chart patterns.
    pub const PATTERNS: u8 = 50;
    /// Shapes of the app's own.
    pub const SHAPES: u8 = 55;
    /// Drawings.
    pub const DRAWINGS: u8 = 60;
    /// Bar replay.
    pub const REPLAY: u8 = 70;
    /// Price alerts.
    pub const ALERTS: u8 = 80;
    /// Order lines and trade marks.
    pub const TRADING: u8 = 90;
    /// A plugin that names no place of its own.
    pub const LAST: u8 = 255;
}

/// A feature of a chart. Every method has an empty default; `hooks` names the ones to call.
///
/// A plugin gets the whole chart and may call anything on it. It is not in the chart while one of
/// its own methods that change it runs, so the chart does not find it then.
pub trait Plugin: Any + Send {
    /// The name its saved state and its events go under.
    fn id(&self) -> &'static str;

    /// The methods to call, asked once when the plugin is added.
    fn hooks(&self) -> Hooks;

    /// Where it stands among the plugins, one of `rank`.
    fn rank(&self) -> u8 {
        rank::LAST
    }

    /// The bars it keeps aside while it shows others in their place. A plugin that stands between
    /// the bars and the chart is part of a chain: each gets what the one before it shows, and
    /// trades, older bars and fresh copies go to the first that holds bars.
    fn held(&self) -> Option<&Bars> {
        None
    }

    /// `held`, to change them.
    fn held_mut(&mut self) -> Option<&mut Bars> {
        None
    }

    /// Stops standing between and gives back the bars it held.
    fn give_back(&mut self, chart: &mut Chart) -> Option<Bars> {
        let _ = chart;
        None
    }

    /// Takes a whole new series and returns what to show in its place.
    fn take(&mut self, chart: &mut Chart, bars: Bars) -> Bars {
        let _ = chart;
        bars
    }

    /// A trade changed the bars it holds: shows what comes of it, unless a plugin after it in the
    /// chain has the chart `covered`. Answers what became of the bars on the chart.
    fn ticked(&mut self, chart: &mut Chart, effect: TickEffect, covered: bool) -> TickEffect {
        let _ = (chart, effect, covered);
        TickEffect::Ignored
    }

    /// `added` older bars came in front of the bars it holds; answers how many the chart got.
    fn prepended(&mut self, chart: &mut Chart, added: usize, covered: bool) -> usize {
        let _ = (chart, added, covered);
        0
    }

    /// Takes a fresh copy of the newest bars into the ones it holds, as `Chart::catch_up`.
    fn catch_up(
        &mut self,
        chart: &mut Chart,
        fresh: Vec<Bar>,
        last_forming: bool,
        covered: bool,
    ) -> bool {
        let _ = (chart, fresh, last_forming, covered);
        false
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

    /// The lowest and highest price of the levels the automatic scale keeps in view whatever bars
    /// are on screen, such as orders. A log scale has no room for zero and below.
    fn levels(&self, chart: &Chart, mode: ScaleMode) -> Option<(f64, f64)> {
        let _ = (chart, mode);
        None
    }

    /// Adds the ids of the panes it has under the price pane, top to bottom. The reader drags
    /// their heights, which `Chart::pane_share` keeps by id.
    fn panes<'a>(&'a self, out: &mut Vec<&'a str>) {
        let _ = out;
    }

    /// The lowest and highest value over the bars of `span` in one of its panes, which the scale
    /// of that pane fits; `None` for a pane of another plugin.
    fn pane_range(&self, pane: &str, span: (usize, usize)) -> Option<(f64, f64)> {
        let _ = (pane, span);
        None
    }

    /// Paints one of its panes, the one at `pane` in `frame.layout.panes`. It is asked for every
    /// pane, those of other plugins too.
    fn paint_pane(&self, chart: &Chart, frame: &Frame, pane: usize, p: &mut dyn Painter) {
        let _ = (chart, frame, pane, p);
    }

    /// Adds the values to tag on the axis, of the price pane or of the one at `pane`.
    fn values<'a>(
        &'a self,
        chart: &Chart,
        frame: &Frame,
        pane: Option<usize>,
        out: &mut Vec<ValueTag<'a>>,
    ) {
        let _ = (chart, frame, pane, out);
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

    /// A click on the price pane that no press took; the plugin at the back is asked first.
    fn click(&mut self, chart: &mut Chart, frame: &Frame, at: Point) -> Option<Response> {
        let _ = (chart, frame, at);
        None
    }

    /// Whether any click on the pane is its own, so a plugin asked earlier takes one only on its
    /// labels and never on its lines.
    fn takes_clicks(&self) -> bool {
        false
    }

    /// Lets go of what it holds and takes back a move half done: a second finger turned the
    /// press into a pinch, or Escape was pressed.
    fn let_go(&mut self, chart: &mut Chart) {
        let _ = chart;
    }

    /// What it does with the crosshair now.
    fn aim(&self) -> Aim {
        Aim::No
    }

    /// Lets go of what is selected, since something else was or a click hit nothing; the event
    /// that tells of it, `None` when nothing was.
    fn deselect(&mut self, chart: &mut Chart) -> Option<ChartEvent> {
        let _ = chart;
        None
    }

    /// Moves its glides one frame on, each a share `k` of the way left: whether something moved,
    /// and whether something still moves. Only a chart with smoothing on steps.
    fn step(&mut self, chart: &mut Chart, k: f64) -> (bool, bool) {
        let _ = (chart, k);
        (false, false)
    }

    /// `step` for what glides by its distance on screen: `target` is the frame everything heads
    /// for.
    fn glide(&mut self, chart: &mut Chart, target: &Frame, k: f64) -> (bool, bool) {
        let _ = (chart, target, k);
        (false, false)
    }

    /// Ends its glides at once, where they head.
    fn land(&mut self, chart: &mut Chart) {
        let _ = chart;
    }

    /// Whether the reader has something of it in hand, such as a tool or a selection, which
    /// Escape lets go of before it ends a replay.
    fn busy(&self) -> bool {
        false
    }

    /// A key; `None` leaves it to the plugins under this one and then to the chart.
    fn key(&mut self, chart: &mut Chart, key: &Key) -> Option<Response> {
        let _ = (chart, key);
        None
    }

    /// Takes back its last change, one it told `Chart::note_change` of; no redraw when it has none.
    fn undo(&mut self, chart: &mut Chart) -> Response {
        let _ = chart;
        Response::default()
    }

    /// Makes the last change it took back again; no redraw when it has none.
    fn redo(&mut self, chart: &mut Chart) -> Response {
        let _ = chart;
        Response::default()
    }

    /// What of it to save with the chart, `Json::Null` for nothing. What the host sets anew each
    /// time, such as orders, does not belong in it.
    fn save(&self) -> Json {
        Json::Null
    }

    /// Takes what `save` once wrote, maybe in an older version: a field that does not read falls
    /// back to its default and never loses the rest.
    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        let _ = (chart, state);
    }

    /// Adds the rows of the price axis its tags take, so level tags step around them.
    fn tag_rows(&self, chart: &Chart, frame: &Frame, taken: &mut Taken) {
        let _ = (chart, frame, taken);
    }

    /// Paints what belongs at `place`, one of those among its hooks. `frame.layer` tells which
    /// part of the picture is wanted.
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
    // By the bit of a hook, the slots that want it: a frame asks dozens of times
    wants: [Vec<usize>; 32],
}

impl Plugins {
    // The slots that want `hook`, which is a single one
    fn wanting(&self, hook: Hooks) -> &[usize] {
        let bit = hook.0.trailing_zeros() as usize;
        self.wants.get(bit).map_or(&[], Vec::as_slice)
    }

    fn with(&self, hook: Hooks) -> impl DoubleEndedIterator<Item = &dyn Plugin> {
        let slots = self.wanting(hook).iter();
        slots.filter_map(|at| self.slots.get(*at)?.plugin.as_deref())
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
        let all = self.slots.iter();
        self.hooks = all.fold(Hooks::default(), |all, s| all | s.hooks);
        self.wants = std::array::from_fn(|bit| {
            let wants = |(at, s): (usize, &Slot)| (s.hooks.0 >> bit & 1 == 1).then_some(at);
            self.slots.iter().enumerate().filter_map(wants).collect()
        });
    }

    fn of_id(&self, id: &str) -> Option<usize> {
        let named = |s: &Slot| s.plugin.as_deref().is_some_and(|p| p.id() == id);
        self.slots.iter().position(named)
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
        let count = self.plugins.wanting(hook).len();
        for i in 0..count {
            let nth = if from_top { count - 1 - i } else { i };
            let Some(at) = self.plugins.wanting(hook).get(nth).copied() else {
                return;
            };
            if let Some(mut held) = self.lift(at) {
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

    pub(crate) fn plugins_levels(&self, mode: ScaleMode) -> Option<(f64, f64)> {
        self.plugins
            .with(Hooks::LEVELS)
            .fold(None, |r, plugin| joined(r, plugin.levels(self, mode)))
    }

    pub(crate) fn plugins_panes(&self) -> Vec<&str> {
        let mut ids = Vec::new();
        for plugin in self.plugins.with(Hooks::PANES) {
            plugin.panes(&mut ids);
        }
        ids
    }

    pub(crate) fn plugins_pane_range(
        &self,
        pane: &str,
        span: (usize, usize),
    ) -> Option<(f64, f64)> {
        let mut plugins = self.plugins.with(Hooks::PANES);
        plugins.find_map(|plugin| plugin.pane_range(pane, span))
    }

    pub(crate) fn paint_pane(&self, frame: &Frame, pane: usize, p: &mut dyn Painter) {
        for plugin in self.plugins.with(Hooks::PANES) {
            plugin.paint_pane(self, frame, pane, p);
        }
    }

    pub(crate) fn plugins_values(&self, frame: &Frame, pane: Option<usize>) -> Vec<ValueTag<'_>> {
        let mut values = Vec::new();
        for plugin in self.plugins.with(Hooks::VALUES) {
            plugin.values(self, frame, pane, &mut values);
        }
        values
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

    pub(crate) fn click_plugins(&mut self, frame: &Frame, at: Point) -> Option<Response> {
        let mut taken = None;
        self.tell_plugins(Hooks::CLICK, &mut |plugin, chart| {
            if taken.is_none() {
                taken = plugin.click(chart, frame, at);
            }
        });
        taken
    }

    /// Whether some plugin takes every click.
    pub fn clicks_taken(&self) -> bool {
        self.plugins.with(Hooks::CLICK).any(Plugin::takes_clicks)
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

    pub(crate) fn aim(&self) -> Aim {
        let aims = self.plugins.with(Hooks::POINTER).map(Plugin::aim);
        aims.fold(Aim::No, Aim::max)
    }

    pub(crate) fn deselect_plugins(&mut self) -> Vec<ChartEvent> {
        let mut events = Vec::new();
        self.tell_from_top(Hooks::SELECT, &mut |plugin, chart| {
            events.extend(plugin.deselect(chart));
        });
        events
    }

    pub(crate) fn step_plugins(&mut self, k: f64) -> (bool, bool) {
        let mut out = (false, false);
        self.tell_plugins(Hooks::MOTION, &mut |plugin, chart| {
            let (moved, moving) = plugin.step(chart, k);
            out = (out.0 | moved, out.1 | moving);
        });
        out
    }

    pub(crate) fn glide_plugins(&mut self, target: &Frame, k: f64) -> (bool, bool) {
        let mut out = (false, false);
        self.tell_plugins(Hooks::MOTION, &mut |plugin, chart| {
            let (moved, moving) = plugin.glide(chart, target, k);
            out = (out.0 | moved, out.1 | moving);
        });
        out
    }

    pub(crate) fn land_plugins(&mut self) {
        self.tell_plugins(Hooks::MOTION, &mut |plugin, chart| plugin.land(chart));
    }

    pub(crate) fn plugins_busy(&self) -> bool {
        self.plugins.with(Hooks::POINTER).any(Plugin::busy)
    }

    /// The first plugin that holds bars, and whether a later one does too.
    pub(crate) fn holder(&self) -> Option<(usize, bool)> {
        let holds = |at: &usize| {
            let slot = self.plugins.slots.get(*at)?;
            slot.plugin.as_deref()?.held().map(|_| *at)
        };
        let mut holders = self.plugins.wanting(Hooks::DATA).iter().filter_map(holds);
        let at = holders.next()?;
        Some((at, holders.next().is_some()))
    }

    pub(crate) fn held_bars(&self, at: usize) -> Option<&Bars> {
        self.plugins.slots.get(at)?.plugin.as_deref()?.held()
    }

    /// Runs `change` on every series aside.
    pub(crate) fn each_held(&mut self, change: &mut dyn FnMut(&mut Bars)) {
        for slot in &mut self.plugins.slots {
            if let Some(bars) = slot.plugin.as_deref_mut().and_then(|p| p.held_mut()) {
                change(bars);
            }
        }
    }

    /// Runs `tell` on the plugin at `at` with the bars it holds.
    pub(crate) fn tell_data<R: Default>(
        &mut self,
        at: usize,
        tell: impl FnOnce(&mut dyn Plugin, &mut Self) -> R,
    ) -> R {
        let Some(mut held) = self.lift(at) else {
            return R::default();
        };
        let out = tell(&mut *held, self);
        self.put_back(at, held);
        out
    }

    /// Ends every stand-in; the bars of the first one that held any.
    pub(crate) fn take_market(&mut self) -> Option<Bars> {
        let mut market = None;
        self.tell_plugins(Hooks::DATA, &mut |plugin, chart| {
            let held = plugin.give_back(chart);
            market = market.take().or(held);
        });
        market
    }

    /// Passes a whole series through the chain.
    pub(crate) fn chained(&mut self, bars: Bars) -> Bars {
        let mut shown = Some(bars);
        self.tell_plugins(Hooks::DATA, &mut |plugin, chart| {
            shown = shown.take().map(|bars| plugin.take(chart, bars));
        });
        shown.unwrap_or_else(|| Bars::new(1))
    }

    pub(crate) fn draws_bricks(&self) -> bool {
        self.plugins.hooks.has(Hooks::paint(Place::Bricks))
    }

    pub(crate) fn plugins_state(&self) -> Vec<(String, Json)> {
        let all = self.plugins.slots.iter();
        let states = all.filter_map(|s| s.plugin.as_deref());
        states
            .map(|p| (p.id().to_owned(), p.save()))
            .filter(|(_, state)| *state != Json::Null)
            .collect()
    }

    /// Hands a saved state to the plugin of an id; false without one.
    pub(crate) fn restore_plugin(&mut self, id: &str, state: &Json) -> bool {
        let found = self.plugins.of_id(id).is_some();
        self.tell_holder(id, &mut |plugin, chart| {
            plugin.restore(chart, state);
            Response::default()
        });
        found
    }

    /// Runs `tell` on the plugin of an id, such as the one that holds the press.
    pub(crate) fn tell_holder(
        &mut self,
        id: &str,
        tell: &mut dyn FnMut(&mut dyn Plugin, &mut Self) -> Response,
    ) -> Response {
        let Some(at) = self.plugins.of_id(id) else {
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
