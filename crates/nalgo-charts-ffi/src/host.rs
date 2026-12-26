//! One chart with its frame buffer and the input buffers the caller fills before a call, so the
//! C ABI and WebAssembly exports pass only numbers and the host owns every allocation.

use nalgo_charts::Chart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::{ChartEvent, Frame, Key, Layer, Magnet, Modifiers, Response, Settings};
use nalgo_charts::drawings::DrawingTool;
use nalgo_charts::paint::Rgba;
use nalgo_charts::theme::Theme;

use crate::encoder::{FrameBuffer, Mark};

/// Fields of one bar in the number input: time in ms, open, high, low, close, volume.
pub const BAR_FIELDS: usize = 6;
/// Longest text input in bytes: indicator source, trade lines and drawings are JSON or script.
pub const MAX_TEXT: usize = 4 * 1024 * 1024;
/// Most bars one load takes.
pub const MAX_BARS: usize = 200_000;

/// What an input did, as bits the caller tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags(pub u32);

impl Flags {
    /// The chart needs drawing again.
    pub const REDRAW: u32 = 1;
    /// The view nears the oldest bar: load older bars and prepend them.
    pub const NEED_HISTORY: u32 = 2;
    /// Drawings changed.
    pub const DRAWINGS_CHANGED: u32 = 4;
    /// A divider drag changed pane heights.
    pub const PANES_CHANGED: u32 = 8;
    /// Replay started from a press in pick mode.
    pub const REPLAY_CHANGED: u32 = 32;
    /// Events with data are queued: read them with `next_event`.
    pub const EVENT: u32 = 64;
    /// A tick opened a bar, so the one before it closed.
    pub const BAR_OPENED: u32 = 128;

    fn of(response: &Response) -> Self {
        let mut bits = if response.redraw { Self::REDRAW } else { 0 };
        for e in &response.events {
            bits |= match e {
                ChartEvent::NeedHistory => Self::NEED_HISTORY,
                ChartEvent::DrawingsChanged => Self::DRAWINGS_CHANGED,
                ChartEvent::PanesResized => Self::PANES_CHANGED,
                ChartEvent::Changed("replay") => Self::REPLAY_CHANGED,
                ChartEvent::Changed(_)
                | ChartEvent::LineDropped(_)
                | ChartEvent::LineButton { .. }
                | ChartEvent::LineLocked { .. }
                | ChartEvent::TradeAt { .. }
                | ChartEvent::Plugin(_)
                | ChartEvent::DrawingSelected(_)
                | ChartEvent::PatternSelected(_) => 0,
            };
        }
        Self(bits)
    }
}

/// The bit `advance` answers while a glide still moves: step again on the next frame.
pub const MOVING: u32 = 2;
/// The bit `advance` answers when the moving view nears the oldest bar: load older bars.
pub const WANTS_HISTORY: u32 = 4;

/// Modifier keys as bits: 1 alt, 2 ctrl, 4 meta, 8 shift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyMods(pub u32);

impl KeyMods {
    fn modifiers(self) -> Modifiers {
        Modifiers {
            alt: self.0 & 1 != 0,
            ctrl: self.0 & 2 != 0,
            meta: self.0 & 4 != 0,
            shift: self.0 & 8 != 0,
        }
    }
}

/// The frame body kept in the buffer while only the crosshair moves.
#[derive(Clone, Debug)]
struct Body {
    revision: u64,
    theme: Theme,
    settings: Settings,
    end: Mark,
    frame: Frame,
}

// The engine new charts run indicators in: the page's module on a web build without the language,
// else the one linked in
fn new_chart(timeframe: &str, period_ms: i64) -> Chart {
    #[cfg(all(target_arch = "wasm32", not(feature = "nsl")))]
    let chart = Chart::with_engine(timeframe, period_ms, crate::imports::engine());
    #[cfg(not(all(target_arch = "wasm32", not(feature = "nsl"))))]
    let chart = Chart::new(timeframe, period_ms);
    nalgo_charts::with_plugins(chart)
}

/// A chart hosted for a client that speaks only numbers.
#[derive(Debug)]
pub struct ChartHost {
    chart: Chart,
    frame: FrameBuffer,
    // Where the body ends in `frame`, valid while the chart's revision, theme and settings hold
    body: Option<Body>,
    // The layered frames: the base then the overlay, kept until the base key changes, and the
    // live part then the top and the pointer; each split is the word where the second part starts
    base: FrameBuffer,
    base_key: Option<u64>,
    base_split: usize,
    live: FrameBuffer,
    live_split: usize,
    numbers: Vec<f64>,
    text: Vec<u8>,
    out: Vec<u8>,
    events: events::Events,
    // The scene frames for GPU hosts, made on first use since the glyph atlas takes a megabyte
    gpu: Option<Box<scenes::Scenes>>,
}

impl Default for ChartHost {
    fn default() -> Self {
        Self::new()
    }
}

fn rgba(word: u32) -> Rgba {
    let [r, g, b, a] = word.to_be_bytes();
    Rgba { r, g, b, a }
}

fn ms(value: f64) -> Option<i64> {
    // Times cross the boundary as f64, exact for every millisecond up to 2^53
    (value.is_finite() && value.abs() < 9.0e15).then_some(value as i64)
}

impl ChartHost {
    /// A one-minute chart with no bars.
    pub fn new() -> Self {
        Self {
            chart: new_chart("1m", 60_000),
            frame: FrameBuffer::default(),
            body: None,
            base: FrameBuffer::default(),
            base_key: None,
            base_split: 0,
            live: FrameBuffer::default(),
            live_split: 0,
            numbers: Vec::new(),
            text: Vec::new(),
            out: Vec::new(),
            events: events::Events::default(),
            gpu: None,
        }
    }

    /// A host around a chart built in Rust, as a native host or a benchmark sets one up.
    pub fn with_chart(chart: Chart) -> Self {
        Self {
            chart,
            ..Self::new()
        }
    }

    /// The number input, `len` long, for the next load.
    pub fn numbers(&mut self, len: usize) -> &mut [f64] {
        self.numbers.clear();
        self.numbers.resize(len.min(MAX_BARS * BAR_FIELDS), 0.0);
        &mut self.numbers
    }

    /// The text input, `len` long, for the next call that reads text.
    pub fn text_input(&mut self, len: usize) -> &mut [u8] {
        self.text.clear();
        self.text.resize(len.min(MAX_TEXT), 0);
        &mut self.text
    }

    fn text_value(&self, len: usize) -> Option<&str> {
        std::str::from_utf8(self.text.get(..len)?).ok()
    }

    /// Starts over with the timeframe in the text input and its period; false when unreadable.
    pub fn configure(&mut self, period_ms: f64, timeframe_len: usize) -> bool {
        let (Some(period), Some(tf)) = (ms(period_ms), self.text_value(timeframe_len)) else {
            return false;
        };
        if period <= 0 || tf.is_empty() {
            return false;
        }
        let theme = self.chart.theme;
        let (w, h) = self.chart.size();
        let smoothing = self.chart.smoothing();
        let look = self.chart.look().clone();
        let locale = self.chart.locale().clone();
        let (shown, exchange) = self.chart.zones();
        let (shown, exchange) = (shown.clone(), exchange.clone());
        self.chart = new_chart(tf, period);
        self.chart.set_zones(shown, exchange);
        self.chart.set_smoothing(smoothing);
        self.chart.set_look(look);
        self.chart.set_locale(locale);
        // A new chart restarts its revisions, so a kept body or base could match by accident
        self.body = None;
        self.base_key = None;
        self.chart.theme = theme;
        self.chart.resize(w, h);
        true
    }

    /// The stored height share of the pane whose indicator id is in the text input; NaN when it
    /// takes the default or the id is unreadable.
    pub fn pane_share(&self, id_len: usize) -> f64 {
        self.text_value(id_len)
            .and_then(|id| self.chart.pane_share(id))
            .unwrap_or(f64::NAN)
    }

    /// Stores the height share of the pane whose indicator id is in the text input; NaN returns
    /// it to the default. False when the id is unreadable.
    pub fn set_pane_share(&mut self, id_len: usize, share: f64) -> bool {
        let Some(id) = self.text_value(id_len).map(str::to_owned) else {
            return false;
        };
        self.chart.set_pane_share(&id, Some(share));
        true
    }

    /// Picks the drawing tool stored under the name in the text input; an empty, unreadable or
    /// unknown name stops drawing. True when a tool is now in use.
    pub fn set_tool(&mut self, name_len: usize) -> bool {
        let tool = self.text_value(name_len).and_then(DrawingTool::from_name);
        self.chart.set_tool(tool);
        tool.is_some()
    }

    /// Sets the colors, each `0xrrggbbaa`.
    pub fn set_theme(&mut self, words: [u32; 8]) {
        let [bg, grid, text, muted, up, down, accent, line] = words.map(rgba);
        self.chart.theme = Theme {
            bg,
            grid,
            text,
            muted,
            up,
            down,
            accent,
            line,
        };
    }

    /// Sets the size in logical pixels.
    pub fn resize(&mut self, width: f64, height: f64) {
        if width.is_finite() && height.is_finite() {
            self.chart.resize(width.max(0.0), height.max(0.0));
        }
    }

    fn bars_from_input(&self, count: usize) -> Vec<Bar> {
        let (rows, _) = self.numbers.as_chunks::<BAR_FIELDS>();
        rows.iter()
            .take(count)
            .filter_map(|&[time, open, high, low, close, volume]| {
                Some(Bar {
                    time: ms(time)?,
                    open,
                    high,
                    low,
                    close,
                    volume,
                })
            })
            .collect()
    }

    /// Replaces the bars with `count` bars from the number input, oldest first.
    pub fn load(&mut self, count: usize, last_forming: bool) {
        let bars = self.bars_from_input(count);
        self.chart.load(bars, last_forming);
    }

    /// Replaces the newest bars with `count` fresh ones from the number input, keeping the view;
    /// false when they do not reach back to the bars held.
    pub fn catch_up(&mut self, count: usize, last_forming: bool) -> bool {
        let bars = self.bars_from_input(count);
        self.chart.catch_up(bars, last_forming)
    }

    /// Adds `count` older bars from the number input; returns how many were new.
    pub fn prepend(&mut self, count: usize) -> usize {
        let bars = self.bars_from_input(count);
        self.chart.prepend(bars)
    }

    /// A trade at `price`: the repaint flag when it was readable, with `EVENT` when it fired
    /// alerts or closed a bar that moved the selected pattern, and `BAR_OPENED` on a new bar.
    pub fn tick(&mut self, at_ms: f64, price: f64, volume: f64) -> Flags {
        let Some(at) = ms(at_ms) else {
            return Flags::default();
        };
        if !price.is_finite() {
            return Flags::default();
        }
        let before = self.chart.live_bar_time();
        self.chart.tick(at, price, volume.max(0.0));
        let mut flags = Flags(Flags::REDRAW);
        if self.chart.live_bar_time() != before {
            flags.0 |= Flags::BAR_OPENED;
        }
        flags.0 |= self.respond(&Response::default()).0;
        if self.queue_pattern_change() {
            flags.0 |= Flags::EVENT;
        }
        flags
    }

    /// A key press whose physical code is in the text input.
    pub fn key(&mut self, code_len: usize, mods: KeyMods, repeat: bool) -> Flags {
        let Some(code) = self.text_value(code_len) else {
            return Flags::default();
        };
        let key = Key {
            code: code.to_owned(),
            modifiers: mods.modifiers(),
            repeat,
        };
        let response = self.chart.key(&key);
        self.respond(&response)
    }

    /// Fits the latest bars again.
    pub fn reset_view(&mut self) {
        self.chart.reset_view();
    }

    /// Draws a frame into the buffer and returns its word count. When only the crosshair moved
    /// since the last frame, the body stays in the buffer and only the overlay is drawn again.
    pub fn render(&mut self) -> usize {
        let (revision, theme, settings) =
            (self.chart.revision(), self.chart.theme, self.chart.settings);
        let kept = self
            .body
            .as_ref()
            .filter(|b| b.revision == revision && b.theme == theme && b.settings == settings);
        let frame = match kept {
            Some(body) => {
                self.frame.truncate(body.end);
                body.frame.clone()
            }
            None => {
                self.frame.clear();
                let frame = self.chart.frame();
                self.chart.render_with(&mut self.frame, &frame, Layer::Body);
                self.body = Some(Body {
                    revision,
                    theme,
                    settings,
                    end: self.frame.mark(),
                    frame: frame.clone(),
                });
                frame
            }
        };
        self.chart
            .render_with(&mut self.frame, &frame, Layer::Pointer);
        self.frame.finish();
        self.frame.words.len()
    }

    /// Draws the layered frames: the base and the overlay only when the base key changed (true
    /// then), the live part, the top and the pointer always. A host keeps the base and the
    /// overlay as images and draws base, live, overlay, then top over each other, so a tick or a
    /// hover repaints a few dozen calls instead of the whole chart.
    pub fn render_layers(&mut self) -> bool {
        let frame = self.chart.frame();
        let key = self.chart.base_key(&frame);
        let fresh = self.base_key != Some(key);
        if fresh {
            self.base.clear();
            self.chart.render_with(&mut self.base, &frame, Layer::Base);
            self.base_split = self.base.mark().words();
            self.chart
                .render_with(&mut self.base, &frame, Layer::Overlay);
            self.base.finish();
            self.base_key = Some(key);
        }
        self.live.clear();
        self.chart.render_with(&mut self.live, &frame, Layer::Live);
        self.live_split = self.live.mark().words();
        self.chart.render_with(&mut self.live, &frame, Layer::Top);
        self.chart
            .render_with(&mut self.live, &frame, Layer::Pointer);
        self.live.finish();
        fresh
    }

    /// The word where the second part of a layered frame starts: the overlay in the base (0),
    /// the top in the live frame (1).
    pub fn layer_split(&self, layer: u32) -> usize {
        match layer {
            0 => self.base_split,
            1 => self.live_split,
            _ => 0,
        }
    }

    /// Sets the time the bar-close countdown reads, in milliseconds since the epoch; a value
    /// that is not finite or below zero hides it. True when the countdown text changed.
    pub fn set_now(&mut self, now_ms: f64) -> bool {
        self.chart.set_now(ms(now_ms).filter(|t| *t >= 0))
    }

    /// Turns smoothing on with a glide time constant of `ms` milliseconds, or off with zero or
    /// a value that is not finite.
    pub fn set_smoothing(&mut self, ms: f64) {
        self.chart.set_smoothing(ms);
    }

    /// Steps the glides to the host's frame time `now_ms`, a monotonic clock in milliseconds:
    /// `Flags::REDRAW` when something moved, `MOVING` while the host should step again on the
    /// next frame, `WANTS_HISTORY` when the moving view nears the oldest bar.
    pub fn advance(&mut self, now_ms: f64) -> u32 {
        let a = self.chart.advance(now_ms);
        (u32::from(a.redraw) * Flags::REDRAW)
            | (u32::from(a.moving) * MOVING)
            | (u32::from(a.need_history) * WANTS_HISTORY)
    }

    /// Sets the magnet: 0 off, 1 weak, 2 strong; any other number is off.
    pub fn set_magnet(&mut self, mode: u32) {
        self.chart.settings.magnet = match mode {
            1 => Magnet::Weak,
            2 => Magnet::Strong,
            _ => Magnet::Off,
        };
    }

    /// Turns mesh mode on or off for every frame: rectangles and thin solid lines then come as
    /// triangles in the vertex buffer, drawn where a vertices op says.
    pub fn set_mesh(&mut self, on: bool) {
        if self.frame.mesh() != on {
            self.frame.set_mesh(on);
            self.base.set_mesh(on);
            self.live.set_mesh(on);
            self.body = None;
            self.base_key = None;
            self.base_split = 0;
            self.live_split = 0;
        }
    }

    /// Any frame by number: 0 the layered base, 1 the layered live part, 2 the single frame.
    pub fn output(&self, which: u32) -> Option<&FrameBuffer> {
        match which {
            2 => Some(&self.frame),
            _ => self.layer_frame(which),
        }
    }

    /// A frame of the last `render_layers`: 0 the base, 1 the live part with the pointer.
    pub fn layer_frame(&self, layer: u32) -> Option<&FrameBuffer> {
        match layer {
            0 => Some(&self.base),
            1 => Some(&self.live),
            _ => None,
        }
    }

    /// The last frame.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }
}

#[cfg(feature = "alerts")]
#[path = "host_alerts.rs"]
mod alerts;
#[cfg(feature = "compare")]
#[path = "host_compare.rs"]
mod compare;
#[path = "host_events.rs"]
pub mod events;
#[path = "host_history.rs"]
mod history;
#[path = "host_input.rs"]
pub mod input;
#[path = "host_look.rs"]
mod look;
#[path = "host_patterns.rs"]
mod patterns;
#[cfg(feature = "renko")]
#[path = "host_renko.rs"]
mod renko;
#[cfg(feature = "replay")]
#[path = "host_replay.rs"]
mod replay;
#[path = "host_scenes.rs"]
pub mod scenes;
#[cfg(feature = "sessions")]
#[path = "host_sessions.rs"]
mod sessions;
#[path = "host_surface.rs"]
mod surface;
#[cfg(feature = "volume-profile")]
#[path = "host_volume_profile.rs"]
mod volume_profile;

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
