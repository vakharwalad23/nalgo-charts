//! The chart: bars, view, scales, bands, indicators, trade lines and drawings together, with
//! the input that moves them and the frame that draws them.

mod alerts;
mod axes;
mod brush;
mod catch_up;
mod compare;
mod countdown;
mod cursor;
mod drawing_edit;
mod drawing_paint;
mod editing;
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
mod overlays;
mod pan;
mod panes;
mod patterns;
mod render;
mod renko;
mod replay;
mod series;
mod settings;
mod studies;
mod study_motion;
mod tags;
mod trade_marks;
mod vwap;
mod wheel;

use std::sync::Arc;

use rust_decimal::Decimal;

pub use alerts::{AlertDrag, AlertLine, MAX_ALERTS};
pub use compare::{Compare, MAX_COMPARES};
pub use cursor::Cursor;
pub use events::{
    ChartEvent, DrawingGrab, Gesture, Key, Modifiers, Pan, Pointer, PointerKind, PointerType,
    Response, RowGrab,
};
pub use frame::{Frame, Layer, Layout, PRICE_AXIS_WIDTH, TIME_AXIS_HEIGHT};
pub use grab::Grab;
pub use history::MAX_UNDO;
pub use levels::Quote;
pub use look::{AxisLook, GridLook, LabelsLook, LegendLook, Look, LookColors};
pub use magnet::{MAGNET_PX, Magnet};
pub use motion::{Advance, MAX_SMOOTH_MS, SETTLE_PX, SMOOTH_MS};
pub use panes::{MIN_PANE_PX, MIN_PLOT_PX};
pub use patterns::{MAX_SHOWN_PATTERNS, PatternPick};
pub use series::ChartType;
pub use settings::Settings;
pub use trade_marks::{MAX_TRADE_MARKS, TradeMark, parse_trade_marks};

use nalgo_charts_time::Zone;

use crate::bands::{PlacedBand, TimeBand, place_bands};
use crate::bars::{Bar, Bars, TickEffect};
use crate::by_id::ById;
use crate::calendar::Calendar;
use crate::drawings::{DrawingPoint, DrawingStyle, DrawingTool, SavedDrawing};
use crate::indicators::{Indicator, IndicatorEngine, default_engine};
use crate::locale::Locale;
use crate::paint::Point;
use crate::plugin::Plugins;
use crate::scale::Scale;
use crate::theme::Theme;
use crate::trading::{InstrumentTerms, TradeLines};
use crate::view::View;

/// A drawing being placed point by point.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// Tool.
    pub tool: DrawingTool,
    /// Points placed so far.
    pub points: Vec<DrawingPoint>,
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
    // The real bars and the bricks' state while the series is Renko
    renko: Option<renko::Renko>,
    timeframe: String,
    engine: Arc<dyn IndicatorEngine>,
    bands: Vec<TimeBand>,
    placed: Vec<PlacedBand>,
    indicators: ById<Indicator>,
    compares: Vec<compare::Compare>,
    replay: Option<replay::Replay>,
    replay_pick: bool,
    history: history::History,
    // Indicator pane heights as shares of the height above the time axis
    pane_shares: ById<f64>,
    lines: TradeLines,
    alerts: Vec<alerts::AlertLine>,
    fired_alerts: Vec<String>,
    trade_marks: Vec<TradeMark>,
    terms: InstrumentTerms,
    patterns: patterns::Overlay,
    drawings: Vec<SavedDrawing>,
    selected: Option<String>,
    tool: Option<DrawingTool>,
    draft: Option<Draft>,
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
    drawing_seq: u64,
    drawings_hidden: bool,
    // The look new drawings take
    next_style: DrawingStyle,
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
    hovered: Option<String>,
    drift: Option<editing::Drift>,
    /// Toggles.
    pub settings: Settings,
    pub(crate) plugins: Plugins,
}

impl Chart {
    /// An empty chart of a timeframe (`1m`, `5m`, `1h`, `1d`) whose bars last `period_ms`.
    pub fn new(timeframe: &str, period_ms: i64) -> Self {
        Self::with_engine(timeframe, period_ms, default_engine())
    }

    /// An empty chart whose indicators run in `engine`.
    pub fn with_engine(timeframe: &str, period_ms: i64, engine: Arc<dyn IndicatorEngine>) -> Self {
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
            renko: None,
            timeframe: timeframe.to_owned(),
            engine,
            bands: Vec::new(),
            placed: Vec::new(),
            indicators: ById::new(),
            compares: Vec::new(),
            replay: None,
            replay_pick: false,
            history: history::History::default(),
            pane_shares: ById::new(),
            lines: TradeLines::default(),
            alerts: Vec::new(),
            fired_alerts: Vec::new(),
            trade_marks: Vec::new(),
            terms: InstrumentTerms::default(),
            patterns: patterns::Overlay::default(),
            drawings: Vec::new(),
            selected: None,
            tool: None,
            draft: None,
            manual: None,
            crosshair: None,
            now: None,
            zone: Zone::UTC,
            calendar,
            gesture: Gesture::Idle,
            pointers: Vec::new(),
            history_asked: false,
            prepended: 0,
            drawing_seq: 0,
            drawings_hidden: false,
            next_style: DrawingStyle::default(),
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
            hovered: None,
            drift: None,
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
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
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

    /// Open time of the bar the ticks build, also behind a replay or renko bricks.
    pub fn live_bar_time(&self) -> Option<i64> {
        let bars = match (&self.renko, &self.replay) {
            (Some(renko), _) => &renko.source,
            (None, Some(replay)) => &replay.full,
            (None, None) => &self.bars,
        };
        bars.last().map(|b| b.time)
    }

    /// The bars.
    pub fn bars(&self) -> &Bars {
        &self.bars
    }

    /// The horizontal view.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// Replaces the bars, as after a load or a timeframe change, and fits the view.
    pub fn load(&mut self, bars: Vec<Bar>, last_forming: bool) {
        self.touch();
        self.replay = None;
        self.history_asked = false;
        self.prepended = 0;
        if self.settings.chart_type == ChartType::Renko {
            let mut source = self.bars.emptied();
            source.load(bars, last_forming);
            self.settle_series(Some(source));
            return;
        }
        self.bars.load(bars, last_forming);
        self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
        self.rerun();
        self.land_view();
    }

    /// Adds older bars at the start, keeping what is on screen in place.
    pub fn prepend(&mut self, older: Vec<Bar>) -> usize {
        self.touch_view();
        if self.renko.is_some() {
            self.history_asked = false;
            let added = self.prepend_renko(older);
            self.prepended += added;
            return added;
        }
        if let Some(replay) = &mut self.replay {
            replay.prepend(older.clone());
        }
        let added = self.bars.prepend(older);
        self.prepended += added;
        if added > 0 {
            self.heikin_ashi = crate::heikin_ashi::heikin_ashi(self.bars.as_slice());
            self.refresh_indicators(added);
            self.scan_patterns();
            self.place();
        }
        self.history_asked = false;
        added
    }

    /// Applies a trade from the stream.
    pub fn tick(&mut self, at_ms: i64, price: f64, volume: f64) -> TickEffect {
        if self.renko.is_some() {
            return self.tick_renko(at_ms, price, volume);
        }
        // Replay hides the live bar; the trade waits in the full bars until replay ends, and
        // alerts still follow the market
        if let Some(replay) = &mut self.replay {
            if let Some(before) = replay.tick(at_ms, price, volume) {
                self.check_alerts(before, price);
            }
            return TickEffect::Ignored;
        }
        let before = self.bars.last().map(|b| b.close);
        let effect = self.bars.tick(at_ms, price, volume);
        if let (Some(before), true) = (before, effect != TickEffect::Ignored) {
            self.check_alerts(before, price);
        }
        if effect != TickEffect::Ignored {
            crate::heikin_ashi::sync(&mut self.heikin_ashi, self.bars.as_slice());
        }
        match effect {
            TickEffect::Ignored => {}
            TickEffect::Updated => {
                // Only the forming bar moved: the live layer, not the base
                self.revision = self.revision.wrapping_add(1);
                self.sync_indicators();
            }
            TickEffect::Opened => {
                self.touch_view();
                let home = self.view.at_home();
                self.view.on_bar_added();
                self.motion_on_open(home);
                self.sync_indicators();
                self.place();
            }
        }
        effect
    }

    /// Sets how many trades the forming bar holds, on a chart whose bars count them (`100t`); a
    /// loaded bar is taken to hold one.
    pub fn set_trades(&mut self, trades: u32) {
        let bars = match (&mut self.renko, &mut self.replay) {
            (Some(renko), _) => &mut renko.source,
            (None, Some(replay)) => &mut replay.full,
            (None, None) => &mut self.bars,
        };
        bars.set_trades(trades);
    }

    /// Sets the running session's open time so live bars line up with the exchange open.
    pub fn set_session_open(&mut self, open_ms: Option<i64>) {
        self.touch();
        self.bars.set_session_open(open_ms);
        if let Some(renko) = &mut self.renko {
            renko.source.set_session_open(open_ms);
        }
        if let Some(replay) = &mut self.replay {
            replay.full.set_session_open(open_ms);
        }
    }

    /// Sets the session bands from the admin session config.
    pub fn set_bands(&mut self, bands: Vec<TimeBand>) {
        self.touch();
        self.bands = bands;
        self.place();
    }

    /// Bands snapped to the bars.
    pub fn placed_bands(&self) -> &[PlacedBand] {
        &self.placed
    }

    pub(super) fn place(&mut self) {
        let times: Vec<i64> = self.bars.as_slice().iter().map(|b| b.time).collect();
        self.placed = place_bands(&self.bands, &times, self.bars.period_ms());
    }

    /// The price at the last trade.
    pub fn ltp(&self) -> Option<Decimal> {
        let close = self.bars.last()?.close;
        crate::trading::from_chart(close)
            .and_then(|p| crate::trading::snap_to_tick(p, self.terms.tick_size))
    }
}

#[cfg(test)]
mod below_zero_tests;
#[cfg(test)]
mod catch_up_tests;
#[cfg(test)]
mod drawing_tests;
#[cfg(test)]
mod fit_lines_tests;
#[cfg(test)]
mod tests;
