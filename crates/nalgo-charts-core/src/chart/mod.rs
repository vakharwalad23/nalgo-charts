//! The chart: bars, view, scales, panes and plugins together, with
//! the input that moves them and the frame that draws them.

mod axes;
mod catch_up;
mod chain;
mod countdown;
mod cursor;
mod events;
mod flow;
pub(crate) mod format;
mod frame;
mod grab;
mod grid;
mod history;
mod input;
mod keys;
mod legend;
mod levels;
mod look;
mod magnet;
mod marks;
mod motion;
mod pan;
mod panes;
mod render;
mod series;
mod settings;
mod state;
mod tags;
mod wheel;
mod zones;

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use rust_decimal::Decimal;

pub use cursor::Cursor;
pub use events::{
    ChartEvent, Event, Gesture, Hold, Key, Modifiers, Pan, PluginEvent, Pointer, PointerKind,
    PointerType, Response, RowGrab,
};
pub use frame::{Frame, Layer, Layout, PRICE_AXIS_WIDTH, TIME_AXIS_HEIGHT};
pub use grab::{Follow, Grab, line_reach};
pub use history::MAX_UNDO;
pub use levels::{Quote, Taken, ValueTag, ink_on};
pub use look::{AxisLook, GridLook, LabelsLook, LegendLook, Look, LookColors};
pub use magnet::{MAGNET_PX, Magnet};
pub use motion::{Advance, MAX_SMOOTH_MS, SETTLE_PX, SMOOTH_MS};
pub use panes::{MIN_PANE_PX, MIN_PLOT_PX};
pub use series::{CandleInk, ChartType, outline};
pub use settings::Settings;
pub use tags::TAG_RADIUS;

use nalgo_charts_time::Zone;

use crate::bars::{Bar, Bars};
use crate::by_id::ById;
use crate::calendar::Calendar;
use crate::json::Json;
use crate::locale::Locale;
use crate::paint::Point;
use crate::plugin::Plugins;
use crate::price::InstrumentTerms;
use crate::scale::Scale;
use crate::theme::Theme;
use crate::view::View;

/// Most events kept for a host that does not take them.
const MAX_EVENTS: usize = 256;

// Mixes the numbers of a base key. The standard hasher guards against chosen keys, which cost a
// tenth of a tick; this one only has to tell a key from the one before it.
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let word = chunk.iter().fold(0, |w, b| w << 8 | u64::from(*b));
            self.write_u64(word);
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        let x = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = x ^ (x >> 32);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

/// One candle chart.
#[derive(Debug)]
pub struct Chart {
    bars: Bars,
    // Heikin Ashi bars of `bars`, kept in step so a switch to that type draws at once
    heikin_ashi: Vec<Bar>,
    view: View,
    width: f64,
    height: f64,
    /// Colors.
    pub theme: Theme,
    look: Look,
    locale: Locale,
    // The price range per bar width a locked scale keeps
    ratio: Option<look::Ratio>,
    quote: Quote,
    timeframe: String,
    // Whether nothing glides, as while past bars replay
    still: bool,
    // Heights of the panes under the price pane as shares of the height above the time axis
    pane_shares: ById<f64>,
    order: history::Order,
    // Saved state of plugins this chart does not have, which goes out again as it came
    stray: Vec<(String, Json)>,
    // Events that came with no input, until the host takes them
    events: Vec<ChartEvent>,
    terms: InstrumentTerms,
    // Price pane scale stretched or moved by hand; `None` fits what is on screen
    manual: Option<Scale>,
    crosshair: Option<Point>,
    // Host clock for the countdown; `None` hides it
    now: Option<i64>,
    // The clock labels show, and the calendar that dates bars of a day or longer and sessions
    zone: Zone,
    calendar: Arc<Calendar>,
    gesture: Gesture,
    pointers: Vec<(i64, Point)>,
    history_asked: bool,
    // Bars older loads put in front since the last full load, which time labels keep their place by
    prepended: usize,
    // Bumped by every change except a crosshair move, so a host can keep the frame body
    revision: u64,
    // Bumped by every change the base layer may show: all but crosshair moves and ticks that
    // only move the forming bar
    base_revision: u64,
    // Glides of the forming bar and the price scale between frames, when a host smooths
    motion: motion::Motion,
    // Flick, zoom and reset still running
    flow: flow::Flow,
    track: flow::Track,
    wheel: wheel::WheelRun,
    // Time of the pointer event being handled; not finite when the host gives none
    clock: f64,
    axis_click: Option<f64>,
    // Device pixels per logical pixel
    pixel: f64,
    cursor: Cursor,
    // Whether the last pointer was a finger or stylus, which need larger handles
    coarse: bool,
    /// Toggles.
    pub settings: Settings,
    pub(crate) plugins: Plugins,
}

impl Chart {
    /// An empty chart of a timeframe (`1m`, `5m`, `1h`, `1d`) whose bars last `period_ms`.
    pub fn new(timeframe: &str, period_ms: i64) -> Self {
        let mut bars = Bars::new(period_ms);
        let calendar = Arc::new(Calendar::default());
        bars.set_calendar(timeframe, &calendar);
        Self {
            bars,
            heikin_ashi: Vec::new(),
            view: View::default(),
            width: 0.0,
            height: 0.0,
            theme: Theme::default(),
            look: Look::default(),
            locale: Locale::default(),
            ratio: None,
            quote: Quote::default(),
            timeframe: timeframe.to_owned(),
            still: false,
            pane_shares: ById::new(),
            order: history::Order::default(),
            stray: Vec::new(),
            events: Vec::new(),
            terms: InstrumentTerms::default(),
            manual: None,
            crosshair: None,
            now: None,
            zone: Zone::UTC,
            calendar,
            gesture: Gesture::Idle,
            pointers: Vec::new(),
            history_asked: false,
            prepended: 0,
            revision: 0,
            base_revision: 0,
            motion: motion::Motion::default(),
            flow: flow::Flow::default(),
            track: flow::Track::default(),
            wheel: wheel::WheelRun::default(),
            clock: f64::NAN,
            axis_click: None,
            pixel: 1.0,
            cursor: Cursor::default(),
            coarse: false,
            settings: Settings::default(),
            plugins: Plugins::default(),
        }
    }

    /// Sets the size in CSS pixels; the first size fits the view to it.
    pub fn resize(&mut self, width: f64, height: f64) {
        self.touch();
        let first = self.width <= 0.0;
        self.width = width.max(0.0);
        self.height = height.max(0.0);
        self.stop_flow();
        if first && self.width > 0.0 {
            self.land_view();
        }
    }

    /// A number that changes whenever anything the frame body draws may have changed: every
    /// call but a hover or leave that only moves the crosshair. The theme and settings are
    /// public fields, so a host compares them as well.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A key, for a `frame()` of the current state, that changes whenever the base layer would
    /// draw differently: its own changes, the
    /// fitted scales (a tick can stretch them), the bars on screen, the tallest volume, the
    /// theme and the settings. Equal keys mean the kept base image is still right.
    pub fn base_key(&self, frame: &Frame) -> u64 {
        let mut h = Mix(0);
        self.base_revision.hash(&mut h);
        let scales = std::iter::once(&frame.price).chain(&frame.panes);
        for s in scales {
            for v in [s.top, s.bottom, s.y, s.height, s.base] {
                v.to_bits().hash(&mut h);
            }
            s.mode.hash(&mut h);
        }
        frame.layout.axis.width.to_bits().hash(&mut h);
        frame.visible.hash(&mut h);
        self.view.shift().to_bits().hash(&mut h);
        // A baseline series splits at the first visible close, which a tick moves when that bar
        // is the forming one
        if let Some(first) = frame.visible.and_then(|(from, _)| self.bars.get(from)) {
            first.close.to_bits().hash(&mut h);
        }
        if let Some(visible) = frame.visible.filter(|_| self.settings.volume) {
            self.volume_most(visible).to_bits().hash(&mut h);
        }
        self.theme.hash(&mut h);
        self.settings.hash(&mut h);
        h.finish()
    }

    /// Marks the picture as changed, all of it.
    pub fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.base_revision = self.base_revision.wrapping_add(1);
    }

    /// Width and height in CSS pixels.
    pub fn size(&self) -> (f64, f64) {
        (self.width, self.height)
    }

    /// The timeframe, such as `5m`.
    pub fn timeframe(&self) -> &str {
        &self.timeframe
    }

    /// The bars.
    pub fn bars(&self) -> &Bars {
        &self.bars
    }

    /// The horizontal view.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// Raises an event no response carries, such as one a trade or a hover led to.
    pub fn raise(&mut self, event: impl Event) {
        if self.events.len() < MAX_EVENTS {
            self.events.push(ChartEvent::plugin(event));
        }
    }

    /// The events raised since the last call, in order. A host takes them after each trade and each
    /// input, before the ones the input itself answered with.
    pub fn take_events(&mut self) -> Vec<ChartEvent> {
        std::mem::take(&mut self.events)
    }

    /// Notes that something over the drawings changed, which only the top layer shows.
    pub fn touch_top(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Where the crosshair is.
    pub fn crosshair(&self) -> Option<Point> {
        self.crosshair
    }

    /// Moves the crosshair, as a press does that shows where its next point goes.
    pub fn set_crosshair(&mut self, at: Option<Point>) {
        self.crosshair = at;
    }

    /// Whether the last pointer was a finger or stylus, which need larger handles and reach
    /// further.
    pub fn coarse(&self) -> bool {
        self.coarse
    }

    /// The price at the last trade.
    pub fn ltp(&self) -> Option<Decimal> {
        let close = self.bars.last()?.close;
        crate::price::from_chart(close)
            .and_then(|p| crate::price::snap_to_tick(p, self.terms.tick_size))
    }
}

#[cfg(test)]
mod catch_up_tests;
