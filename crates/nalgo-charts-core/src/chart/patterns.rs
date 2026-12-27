//! The chart pattern overlay: which patterns show, their lines and labels, the one selected
//! and what a tap on them does.

use rust_decimal::Decimal;

use super::events::{ChartEvent, Response};
use super::tags::TAG_RADIUS;
use super::{Chart, ChartType, Frame};
use crate::bars::DAY_MS;
use crate::drawings::{DrawingPoint, DrawingStyle, DrawingTool, SavedDrawing, distance_to_segment};
use crate::locale::{Word, words};
use crate::number::within;
use crate::paint::{Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle, text_width};
use crate::patterns::{
    Direction, Expected, Line, Pattern, PatternKind, PatternScan, Scale, Stage, end_index,
};
use crate::trading::{from_chart, snap_to_tick};

/// Most patterns drawn at once; past it the chart hides the oldest ended ones.
pub const MAX_SHOWN_PATTERNS: usize = 12;
/// Pixels from a pattern's line that still take it, for a mouse and for a finger.
const PATTERN_REACH_PX: (f64, f64) = (5.0, 12.0);
/// Room a pattern label adds to the height of its text.
const LABEL_PAD: f64 = 5.0;
/// Space between a pattern and its label.
const LABEL_GAP: f64 = 8.0;
/// Space above the legend's first row, which pattern labels keep free with the row itself.
const LEGEND_TOP: f64 = 6.0;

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

/// The overlay of one chart; without a scan nothing shows and nothing is computed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Overlay {
    scan: Option<PatternScan>,
    min_quality: u8,
    selected: Option<u64>,
    // The selected pattern moved on a closed bar and the client has not heard yet
    changed: bool,
}

impl Overlay {
    /// Whether the overlay is off.
    pub(super) fn is_empty(&self) -> bool {
        self.scan.is_none()
    }
}

/// A pattern laid out on the plot.
struct Placed<'a> {
    pattern: &'a Pattern,
    lines: Vec<[Point; 2]>,
    swings: Vec<Point>,
    tentative: Option<[Point; 2]>,
    label: Rect,
    text: String,
}

const fn stage_word(stage: Stage) -> Word {
    match stage {
        Stage::Forming => words::STAGE_FORMING,
        Stage::Breakout => words::STAGE_BREAKOUT,
        Stage::Failed => words::STAGE_FAILED,
        Stage::Target => words::STAGE_TARGET,
        Stage::Invalidated => words::STAGE_INVALIDATED,
        Stage::Expired => words::STAGE_EXPIRED,
    }
}

const fn kind_word(kind: PatternKind) -> Word {
    Word {
        key: kind.name(),
        english: kind.label(),
    }
}

impl Chart {
    /// Shows the patterns found at `scales` with at least `min_quality`; no scale hides them.
    pub fn set_patterns(&mut self, scales: &[Scale], min_quality: u8) {
        self.touch();
        self.patterns.min_quality = min_quality;
        if scales.is_empty() {
            self.patterns = Overlay::default();
            return;
        }
        let same = self
            .patterns
            .scan
            .as_ref()
            .is_some_and(|s| s.scales().eq(scales.iter().copied()));
        if !same {
            let daily = self.bars.period_ms() >= DAY_MS;
            self.patterns.scan = Some(PatternScan::new(scales, daily));
            self.scan_patterns();
        }
    }

    // Bricks are no bars a pattern rule knows, so a Renko series has none to scan
    fn scannable(&self) -> usize {
        if self.settings.chart_type == ChartType::Renko {
            0
        } else {
            self.bars.closed()
        }
    }

    pub(super) fn scan_patterns(&mut self) {
        let closed = self.scannable();
        if let Some(scan) = &mut self.patterns.scan {
            scan.run(self.bars.as_slice().get(..closed).unwrap_or_default());
            self.after_scan();
        }
    }

    pub(super) fn sync_patterns(&mut self) {
        let closed = self.scannable();
        if let Some(scan) = &mut self.patterns.scan
            && scan.sync(self.bars.as_slice().get(..closed).unwrap_or_default())
        {
            self.after_scan();
        }
    }

    fn after_scan(&mut self) {
        let Some(id) = self.patterns.selected else {
            return;
        };
        if self.pattern(id).is_none() {
            self.patterns.selected = None;
        }
        self.patterns.changed = true;
    }

    fn pattern(&self, id: u64) -> Option<&Pattern> {
        self.patterns.scan.as_ref()?.get(id)
    }

    /// The selected pattern as it stands now.
    pub fn selected_pattern(&self) -> Option<PatternPick> {
        let p = self.pattern(self.patterns.selected?)?;
        let level = |v: Option<f64>| {
            v.and_then(from_chart)
                .and_then(|d| snap_to_tick(d, self.terms.tick_size))
        };
        Some(PatternPick {
            id: p.id,
            kind: p.kind.name(),
            label: self.locale.words.text(kind_word(p.kind)).to_owned(),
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

    /// The selected pattern when a closed bar moved it since the last call, for the client to
    /// hear about; the inner `None` when it is gone.
    pub fn take_pattern_change(&mut self) -> Option<Option<PatternPick>> {
        std::mem::take(&mut self.patterns.changed).then(|| self.selected_pattern())
    }

    /// Selects the pattern `id` and brings it on screen, whatever its stage or quality; false
    /// when it is not on the loaded bars at the scales shown.
    pub fn focus_pattern(&mut self, id: u64) -> bool {
        let Some(p) = self.pattern(id) else {
            return false;
        };
        let taken = self.patterns.scan.as_ref().map_or(0, PatternScan::taken);
        let (from, to) = (p.first_index() as f64, end_index(p, taken) as f64);
        self.touch();
        self.stop_flow();
        self.patterns.selected = Some(id);
        let width = self.layout().plot.width;
        self.view.show(from, to, self.bars.len(), width);
        self.manual = None;
        true
    }

    /// Lets go of the selected pattern; false when none was.
    pub fn clear_pattern(&mut self) -> bool {
        self.touch();
        self.patterns.selected.take().is_some()
    }

    /// Adds the selected pattern's lines as trend lines the user owns; false when none is
    /// selected or it has no line.
    pub fn copy_pattern(&mut self) -> bool {
        let Some(p) = self.patterns.selected.and_then(|id| self.pattern(id)) else {
            return false;
        };
        let taken = self.patterns.scan.as_ref().map_or(0, PatternScan::taken);
        let (from, to) = (p.first_index(), end_index(p, taken));
        let point = |line: &Line, index: u64| {
            let at = i64::try_from(index).ok()?;
            Some(DrawingPoint {
                timestamp: self.bars.time_of_index(at)?,
                value: line.at(index as f64),
            })
        };
        let lines: Vec<Vec<DrawingPoint>> = [p.upper, p.lower]
            .into_iter()
            .flatten()
            .filter_map(|l| Some(vec![point(&l, from)?, point(&l, to)?]))
            .collect();
        if lines.is_empty() {
            return false;
        }
        self.touch();
        let before = self.drawings.clone();
        for points in lines {
            self.drawing_seq += 1;
            let first = points.first().map_or(0, |p| p.timestamp.unsigned_abs());
            self.drawings.push(SavedDrawing {
                id: format!("d{first:x}{:x}", self.drawing_seq),
                tool: DrawingTool::Segment,
                points,
                text: None,
                style: DrawingStyle::default(),
                locked: false,
            });
        }
        self.remember(before);
        true
    }

    pub(super) fn drop_pattern(&mut self) -> Option<ChartEvent> {
        self.patterns
            .selected
            .take()
            .map(|_| ChartEvent::PatternSelected(None))
    }

    /// The pattern a click at `at` selects.
    pub(super) fn pattern_at(&self, frame: &Frame, at: Point) -> Option<u64> {
        if !frame.layout.plot.contains(at) {
            return None;
        }
        let (mouse, finger) = PATTERN_REACH_PX;
        let reach = if self.coarse { finger } else { mouse };
        // While a click trades, only the label takes it, so the lines never swallow an order
        let labels_only = self.settings.click_trade.is_some();
        let placed = self.placed_patterns(frame);
        let near = |l: &[Point; 2]| {
            let [a, b] = *l;
            distance_to_segment(at, a, b) <= reach
        };
        placed
            .iter()
            .find(|p| p.label.contains(at))
            .or_else(|| {
                placed
                    .iter()
                    .find(|p| !labels_only && p.lines.iter().any(near))
            })
            .map(|p| p.pattern.id)
    }

    pub(super) fn click_pattern(&mut self, frame: &Frame, at: Point) -> Option<Response> {
        let id = self.pattern_at(frame, at)?;
        let mut events = Vec::new();
        if self.selected.take().is_some() {
            events.push(ChartEvent::DrawingSelected(None));
        }
        self.patterns.selected = Some(id);
        events.push(ChartEvent::PatternSelected(self.selected_pattern()));
        Some(Response {
            redraw: true,
            events,
        })
    }

    fn placed_patterns(&self, frame: &Frame) -> Vec<Placed<'_>> {
        let (Some(scan), Some((from, to))) = (&self.patterns.scan, frame.visible) else {
            return Vec::new();
        };
        let mut shown = scan.shown(
            (from as u64, to as u64),
            self.patterns.min_quality,
            MAX_SHOWN_PATTERNS,
        );
        // A focused pattern shows whatever its stage or quality
        if let Some(p) = self.patterns.selected.and_then(|id| scan.get(id))
            && !shown.iter().any(|s| s.id == p.id)
        {
            shown.push(p);
        }
        let plot = frame.layout.plot;
        let at =
            |index: f64, price: f64| Point::new(self.x_at(frame, index), frame.price.y_of(price));
        let foot = self.legend_foot();
        let room = Rect::new(plot.x, plot.y + foot, plot.width, plot.height - foot);
        let mut labels: Vec<Rect> = Vec::new();
        shown
            .into_iter()
            .map(|p| {
                let (first, end) = (p.first_index() as f64, end_index(p, scan.taken()) as f64);
                let lines: Vec<[Point; 2]> = [p.upper, p.lower]
                    .into_iter()
                    .flatten()
                    .map(|l| [at(first, l.at(first)), at(end, l.at(end))])
                    .collect();
                let swings: Vec<Point> = p
                    .pivots
                    .iter()
                    .map(|v| at(v.index as f64, v.price))
                    .collect();
                let tentative = (p.stage == Stage::Forming)
                    .then(|| scan.tentative(p.scale))
                    .flatten()
                    .filter(|t| t.index > p.last_index())
                    .and_then(|t| Some([*swings.last()?, at(t.index as f64, t.price)]));
                let word = |w| self.locale.words.text(w);
                let text = format!(
                    "{} {} {}",
                    word(kind_word(p.kind)),
                    p.quality,
                    word(stage_word(p.stage))
                );
                let label = label_rect(p, (&text, self.text_px()), &swings, &lines, room, &labels);
                labels.push(label);
                Placed {
                    pattern: p,
                    lines,
                    swings,
                    tentative,
                    label,
                    text,
                }
            })
            .collect()
    }

    // Height under the top of the plot where the legend prints the bar's prices
    fn legend_foot(&self) -> f64 {
        LEGEND_TOP + self.look.legend_row()
    }

    fn pattern_tone(&self, p: &Pattern) -> Rgba {
        if matches!(p.stage, Stage::Failed | Stage::Invalidated | Stage::Expired) {
            return self.theme.muted;
        }
        match p.direction.map_or(p.expected, Expected::from) {
            Expected::Up => self.theme.up,
            Expected::Down => self.theme.down,
            Expected::Either => self.theme.accent,
        }
    }

    pub(super) fn draw_patterns(&self, p: &mut dyn Painter, frame: &Frame) {
        for placed in self.placed_patterns(frame) {
            let selected = self.patterns.selected == Some(placed.pattern.id);
            let tone = self.pattern_tone(placed.pattern);
            if let ([a, b], true) = (placed.lines.as_slice(), selected) {
                p.fill_path(&[a[0], a[1], b[1], b[0]], tone.with_alpha(0.08));
            }
            p.stroke_path(
                &placed.swings,
                Stroke::solid(tone.with_alpha(if selected { 0.8 } else { 0.45 }), 1.0),
            );
            if let Some(leg) = placed.tentative {
                p.stroke_path(&leg, Stroke::dashed(tone.with_alpha(0.45), 1.0));
            }
            let width = if selected { 2.0 } else { 1.0 };
            for line in &placed.lines {
                p.stroke_path(line, Stroke::solid(tone, width));
            }
            if selected {
                self.draw_pattern_levels(p, frame, &placed);
            }
            p.fill_round_rect(
                placed.label,
                TAG_RADIUS,
                if selected { tone } else { self.theme.bg },
            );
            p.text(
                &placed.text,
                Point::new(
                    placed.label.x + placed.label.width / 2.0,
                    placed.label.y + placed.label.height / 2.0,
                ),
                TextStyle {
                    color: if selected { self.theme.bg } else { tone },
                    size: self.text_px(),
                    align: Align::Center,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    fn draw_pattern_levels(&self, p: &mut dyn Painter, frame: &Frame, placed: &Placed<'_>) {
        let plot = frame.layout.plot;
        let decimals = self.terms.decimals() as usize;
        let from = placed.swings.last().map_or(plot.x, |s| s.x.max(plot.x));
        let pattern = placed.pattern;
        let levels = [
            (words::PATTERN_BREAKOUT, pattern.breakout, self.theme.text),
            (words::PATTERN_TARGET, pattern.target, self.theme.up),
            (
                words::PATTERN_RULED_OUT,
                pattern.invalidation,
                self.theme.down,
            ),
        ];
        for (name, level, color) in levels {
            let Some(level) = level else { continue };
            let y = frame.price.y_of(level);
            if y < plot.y || y > plot.bottom() {
                continue;
            }
            p.stroke_path(
                &[Point::new(from, y), Point::new(plot.right(), y)],
                Stroke::dashed(color.with_alpha(0.8), 1.0),
            );
            p.text(
                &self.locale.words.fill(
                    name,
                    &[("price", &self.locale.numbers.text(level, decimals))],
                ),
                Point::new(plot.right() - 6.0, y - 3.0),
                TextStyle {
                    color,
                    size: self.text_px(),
                    align: Align::Right,
                    baseline: Baseline::Bottom,
                },
            );
        }
    }
}

// Above a pattern that breaks down or either way, below one that breaks up, moved away from the
// labels already placed and kept inside the room under the legend
fn label_rect(
    p: &Pattern,
    (text, size): (&str, f64),
    swings: &[Point],
    lines: &[[Point; 2]],
    room: Rect,
    taken: &[Rect],
) -> Rect {
    let points = || swings.iter().chain(lines.iter().flatten());
    let fold = |f: fn(f64, f64) -> f64, by: fn(&Point) -> f64| points().map(by).reduce(f);
    let (left, right) = (
        fold(f64::min, |q| q.x).unwrap_or(room.x).max(room.x),
        fold(f64::max, |q| q.x).unwrap_or(room.x).min(room.right()),
    );
    let width = text_width(text, size) + 10.0;
    let tall = size + LABEL_PAD;
    let below = p.expected == Expected::Up;
    let step = if below { tall } else { -tall };
    let y = if below {
        fold(f64::max, |q| q.y).unwrap_or(room.y) + LABEL_GAP
    } else {
        fold(f64::min, |q| q.y).unwrap_or(room.y) - LABEL_GAP - tall
    };
    let x = within(
        (left + right) / 2.0 - width / 2.0,
        room.x,
        (room.right() - width).max(room.x),
    );
    let bottom = room.bottom() - tall;
    let top = room.y.min(bottom);
    let inside = |y: f64| within(y, top, bottom);
    let mut rect = Rect::new(x, inside(y), width, tall);
    let clash = |r: &Rect| {
        taken
            .iter()
            .any(|t| r.x < t.right() && t.x < r.right() && r.y < t.bottom() && t.y < r.bottom())
    };
    // At the edge of the room the only free room is back over the pattern
    for step in [step, -step] {
        rect.y = inside(y);
        for _ in 0..taken.len() {
            if !clash(&rect) {
                return rect;
            }
            rect.y = inside(rect.y + step);
        }
        if !clash(&rect) {
            return rect;
        }
    }
    rect
}

#[cfg(test)]
#[path = "patterns_tests.rs"]
mod tests;
