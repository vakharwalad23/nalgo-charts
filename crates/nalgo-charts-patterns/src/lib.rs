//! Chart patterns: found on the closed bars, drawn over them with their levels, and selected by a
//! press. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_patterns::{Patterns, PatternsChart, Scale};
//!
//! let mut chart = Chart::new("1m", 60_000).with(Patterns::default());
//! chart.set_patterns(&[Scale::Medium], 5);
//! assert!(chart.selected_pattern().is_none());
//! ```

mod overlay;
mod scan;

use nalgo_charts_core::bars::DAY_MS;
use nalgo_charts_core::chart::{
    Chart, ChartEvent, ChartType, Cursor, Event, Frame, Pointer, Response,
};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::{Painter, Point};
use nalgo_charts_core::plugin::{Change, Hooks, Place, Plugin, rank};
use nalgo_charts_core::price::{from_chart, snap_to_tick};
use rust_decimal::Decimal;

pub use nalgo_charts_detect::{
    Direction, Expected, Line, Pattern, PatternKind, Pivot, Scale, Stage,
};
pub use overlay::MAX_SHOWN_PATTERNS;
pub use scan::{MAX_KEPT, PatternScan, end_index};

const ID: &str = "patterns";

/// A selected pattern as the client shows it, prices on the tick grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternPick {
    /// Id a chart pattern rule watches.
    pub id: u64,
    /// Pattern name, such as `double_top`.
    pub kind: &'static str,
    /// Name as people read it.
    pub label: String,
    /// Pivot scale.
    pub scale: Scale,
    /// Stage.
    pub stage: Stage,
    /// The breakout it points to.
    pub expected: Expected,
    /// The way it broke, once it did.
    pub direction: Option<Direction>,
    /// Quality, 1 to 10.
    pub quality: u8,
    /// Breakout level.
    pub breakout: Option<Decimal>,
    /// Measured target.
    pub target: Option<Decimal>,
    /// Invalidation level.
    pub invalidation: Option<Decimal>,
}

/// What the patterns report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternEvent {
    /// The selected chart pattern changed, or moved to a new stage on a closed bar; `None` when none is
    /// selected any more.
    Selected(Option<PatternPick>),
}

impl Event for PatternEvent {
    fn plugin(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        "selected"
    }

    fn data(&self) -> Json {
        let Self::Selected(Some(p)) = self else {
            return Json::object([("id", Json::Null)]);
        };
        let level = |v: Option<Decimal>| Json::from(v.map(|v| v.to_string()));
        let direction = p.direction.map(|d| match d {
            Direction::Up => "up",
            Direction::Down => "down",
        });
        let expected = match p.expected {
            Expected::Up => "up",
            Expected::Down => "down",
            Expected::Either => "either",
        };
        Json::object([
            // Ids are 52 bits, so a float holds each exactly
            ("id", Json::Number(p.id as f64)),
            ("kind", p.kind.into()),
            ("label", p.label.as_str().into()),
            ("scale", p.scale.name().into()),
            ("stage", p.stage.name().into()),
            ("expected", expected.into()),
            ("direction", direction.into()),
            ("quality", Json::Number(f64::from(p.quality))),
            ("breakout", level(p.breakout)),
            ("target", level(p.target)),
            ("invalidation", level(p.invalidation)),
        ])
    }

    fn code(&self) -> u32 {
        9
    }
}

/// The chart patterns plugin; until scales are set nothing shows and nothing is computed.
#[derive(Clone, Debug, Default)]
pub struct Patterns {
    scan: Option<PatternScan>,
    min_quality: u8,
    selected: Option<u64>,
    // The selected pattern moved on a closed bar and the host has not heard yet
    changed: bool,
}

/// What a chart with chart patterns can do. A chart without the plugin shows none.
pub trait PatternsChart {
    /// Shows the patterns found at `scales` with at least `min_quality`; no scale hides them.
    fn set_patterns(&mut self, scales: &[Scale], min_quality: u8);

    /// The selected pattern as it stands now.
    fn selected_pattern(&self) -> Option<PatternPick>;

    /// The selected pattern when a closed bar moved it since the last call, for the host to
    /// hear about; the inner `None` when it is gone.
    fn take_pattern_change(&mut self) -> Option<Option<PatternPick>>;

    /// Selects the pattern `id` and brings it on screen, whatever its stage or quality; false
    /// when it is not on the loaded bars at the scales shown.
    fn focus_pattern(&mut self, id: u64) -> bool;

    /// Lets go of the selected pattern; false when none was.
    fn clear_pattern(&mut self) -> bool;

    /// The lines of the selected pattern, each from one time and price to another, for a host to
    /// draw as its own.
    fn pattern_lines(&self) -> Vec<[(i64, f64); 2]>;
}

impl PatternsChart for Chart {
    fn set_patterns(&mut self, scales: &[Scale], min_quality: u8) {
        self.with_plugin(|held: &mut Patterns, chart| held.set(chart, scales, min_quality));
    }

    fn selected_pattern(&self) -> Option<PatternPick> {
        self.plugin::<Patterns>()?.picked(self)
    }

    fn take_pattern_change(&mut self) -> Option<Option<PatternPick>> {
        self.with_plugin(|held: &mut Patterns, chart| {
            std::mem::take(&mut held.changed).then(|| held.picked(chart))
        })?
    }

    fn focus_pattern(&mut self, id: u64) -> bool {
        self.with_plugin(|held: &mut Patterns, chart| {
            let Some(p) = held.pattern(id) else {
                return false;
            };
            let (from, to) = (p.first_index() as f64, end_index(p, held.taken()) as f64);
            held.selected = Some(id);
            chart.show_bars(from, to);
            true
        })
        .unwrap_or(false)
    }

    fn clear_pattern(&mut self) -> bool {
        self.with_plugin(|held: &mut Patterns, chart| {
            chart.touch();
            held.selected.take().is_some()
        })
        .unwrap_or(false)
    }

    fn pattern_lines(&self) -> Vec<[(i64, f64); 2]> {
        self.plugin::<Patterns>()
            .map_or_else(Vec::new, |held| held.lines(self))
    }
}

impl Patterns {
    fn set(&mut self, chart: &mut Chart, scales: &[Scale], min_quality: u8) {
        chart.touch();
        self.min_quality = min_quality;
        if scales.is_empty() {
            *self = Self::default();
            return;
        }
        let shown = self.scan.as_ref();
        if !shown.is_some_and(|s| s.scales().eq(scales.iter().copied())) {
            let daily = chart.bars().period_ms() >= DAY_MS;
            self.scan = Some(PatternScan::new(scales, daily));
            self.follow(chart, true);
        }
    }

    fn pattern(&self, id: u64) -> Option<&Pattern> {
        self.scan.as_ref()?.get(id)
    }

    fn taken(&self) -> usize {
        self.scan.as_ref().map_or(0, PatternScan::taken)
    }

    // Takes the newly closed bars, or every one `anew`
    fn follow(&mut self, chart: &Chart, anew: bool) {
        let Some(scan) = &mut self.scan else { return };
        // Bricks are no bars a pattern rule knows, so a Renko series has none to scan
        let closed = if chart.settings.chart_type == ChartType::Renko {
            0
        } else {
            chart.bars().closed()
        };
        let bars = chart.bars().as_slice().get(..closed).unwrap_or_default();
        let moved = if anew {
            scan.run(bars);
            true
        } else {
            scan.sync(bars)
        };
        if let Some(id) = self.selected.filter(|_| moved) {
            if self.pattern(id).is_none() {
                self.selected = None;
            }
            self.changed = true;
        }
    }

    /// The selected pattern as it stands now.
    fn picked(&self, chart: &Chart) -> Option<PatternPick> {
        let p = self.pattern(self.selected?)?;
        let level = |v: Option<f64>| {
            v.and_then(from_chart)
                .and_then(|d| snap_to_tick(d, chart.terms().tick_size))
        };
        Some(PatternPick {
            id: p.id,
            kind: p.kind.name(),
            label: chart
                .locale()
                .words
                .text(overlay::kind_word(p.kind))
                .to_owned(),
            scale: p.scale,
            stage: p.stage,
            expected: p.expected,
            direction: p.direction,
            quality: p.quality,
            breakout: level(p.breakout),
            target: level(p.target),
            invalidation: level(p.invalidation),
        })
    }

    fn lines(&self, chart: &Chart) -> Vec<[(i64, f64); 2]> {
        let Some(p) = self.selected.and_then(|id| self.pattern(id)) else {
            return Vec::new();
        };
        let (from, to) = (p.first_index(), end_index(p, self.taken()));
        let point = |line: &Line, index: u64| {
            let at = i64::try_from(index).ok()?;
            Some((chart.bars().time_of_index(at)?, line.at(index as f64)))
        };
        [p.upper, p.lower]
            .into_iter()
            .flatten()
            .filter_map(|l| Some([point(&l, from)?, point(&l, to)?]))
            .collect()
    }
}

impl Plugin for Patterns {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        Hooks::BARS | Hooks::POINTER | Hooks::CLICK | Hooks::SELECT | Hooks::paint(Place::Overlay)
    }

    fn rank(&self) -> u8 {
        rank::PATTERNS
    }

    fn bars(&mut self, chart: &mut Chart, change: Change) {
        self.follow(
            chart,
            matches!(change, Change::Loaded | Change::Prepended(_)),
        );
    }

    fn marks(&self, _: &Chart) -> bool {
        self.scan.is_some()
    }

    fn hover(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        self.pattern_at(chart, frame, p.at).map(|_| Cursor::Press)
    }

    fn click(&mut self, chart: &mut Chart, frame: &Frame, at: Point) -> Option<Response> {
        let id = self.pattern_at(chart, frame, at)?;
        let mut events = chart.deselect();
        self.selected = Some(id);
        events.push(ChartEvent::plugin(PatternEvent::Selected(
            self.picked(chart),
        )));
        Some(Response::all(events))
    }

    fn deselect(&mut self, _: &mut Chart) -> Option<ChartEvent> {
        let selected = self.selected.take();
        selected.map(|_| ChartEvent::plugin(PatternEvent::Selected(None)))
    }

    fn save(&self) -> Json {
        let scales = self.scan.iter().flat_map(PatternScan::scales);
        Json::object([
            (
                "scales",
                Json::List(scales.map(|s| s.name().into()).collect()),
            ),
            ("min_quality", Json::Number(f64::from(self.min_quality))),
        ])
    }

    fn restore(&mut self, chart: &mut Chart, state: &Json) {
        let scales = state.get("scales").and_then(Json::list).unwrap_or_default();
        let read = |s: &Json| Scale::parse(s.text()?);
        let scales: Vec<Scale> = scales.iter().filter_map(read).collect();
        let quality = state.get("min_quality").and_then(Json::number);
        self.selected = None;
        self.set(chart, &scales, quality.unwrap_or(0.0) as u8);
    }

    fn busy(&self) -> bool {
        self.selected.is_some_and(|id| self.pattern(id).is_some())
    }

    fn paint(&self, chart: &Chart, frame: &Frame, _: Place, p: &mut dyn Painter) {
        self.draw_patterns(chart, p, frame);
    }
}
