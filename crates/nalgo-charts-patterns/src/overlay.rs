//! The patterns on the chart: which ones show, their lines, labels and levels, and what a press
//! finds.

use nalgo_charts_core::chart::{Chart, Frame, TAG_RADIUS};
use nalgo_charts_core::locale::{Word, words};
use nalgo_charts_core::number::within;
use nalgo_charts_core::paint::{
    Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle, distance_to_segment, text_width,
};
use nalgo_charts_detect::{Expected, Pattern, PatternKind, Stage};

use super::Patterns;
use super::scan::end_index;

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

pub(super) const fn kind_word(kind: PatternKind) -> Word {
    Word {
        key: kind.name(),
        english: kind.label(),
    }
}

// Height under the top of the plot where the legend prints the bar's prices
fn legend_foot(chart: &Chart) -> f64 {
    LEGEND_TOP + chart.look().legend_row()
}

fn pattern_tone(chart: &Chart, p: &Pattern) -> Rgba {
    if matches!(p.stage, Stage::Failed | Stage::Invalidated | Stage::Expired) {
        return chart.theme.muted;
    }
    match p.direction.map_or(p.expected, Expected::from) {
        Expected::Up => chart.theme.up,
        Expected::Down => chart.theme.down,
        Expected::Either => chart.theme.accent,
    }
}

impl Patterns {
    /// The pattern a click at `at` selects.
    pub(super) fn pattern_at(&self, chart: &Chart, frame: &Frame, at: Point) -> Option<u64> {
        if !frame.layout.plot.contains(at) {
            return None;
        }
        let (mouse, finger) = PATTERN_REACH_PX;
        let reach = if chart.coarse() { finger } else { mouse };
        // While something else takes any click, only the label takes it, so the lines never swallow one
        let labels_only = chart.clicks_taken();
        let placed = self.placed_patterns(chart, frame);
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

    fn placed_patterns(&self, chart: &Chart, frame: &Frame) -> Vec<Placed<'_>> {
        let (Some(scan), Some((from, to))) = (&self.scan, frame.visible) else {
            return Vec::new();
        };
        let mut shown = scan.shown(
            (from as u64, to as u64),
            self.min_quality,
            MAX_SHOWN_PATTERNS,
        );
        // A focused pattern shows whatever its stage or quality
        if let Some(p) = self.selected.and_then(|id| scan.get(id))
            && !shown.iter().any(|s| s.id == p.id)
        {
            shown.push(p);
        }
        let plot = frame.layout.plot;
        let at =
            |index: f64, price: f64| Point::new(chart.x_at(frame, index), frame.price.y_of(price));
        let foot = legend_foot(chart);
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
                let word = |w| chart.locale().words.text(w);
                let text = format!(
                    "{} {} {}",
                    word(kind_word(p.kind)),
                    p.quality,
                    word(stage_word(p.stage))
                );
                let label = label_rect(p, (&text, chart.text_px()), &swings, &lines, room, &labels);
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

    pub(super) fn draw_patterns(&self, chart: &Chart, p: &mut dyn Painter, frame: &Frame) {
        for placed in self.placed_patterns(chart, frame) {
            let selected = self.selected == Some(placed.pattern.id);
            let tone = pattern_tone(chart, placed.pattern);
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
                self.draw_pattern_levels(chart, p, frame, &placed);
            }
            p.fill_round_rect(
                placed.label,
                TAG_RADIUS,
                if selected { tone } else { chart.theme.bg },
            );
            p.text(
                &placed.text,
                Point::new(
                    placed.label.x + placed.label.width / 2.0,
                    placed.label.y + placed.label.height / 2.0,
                ),
                TextStyle {
                    color: if selected { chart.theme.bg } else { tone },
                    size: chart.text_px(),
                    align: Align::Center,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    fn draw_pattern_levels(
        &self,
        chart: &Chart,
        p: &mut dyn Painter,
        frame: &Frame,
        placed: &Placed<'_>,
    ) {
        let plot = frame.layout.plot;
        let decimals = chart.terms().decimals() as usize;
        let from = placed.swings.last().map_or(plot.x, |s| s.x.max(plot.x));
        let pattern = placed.pattern;
        let levels = [
            (words::PATTERN_BREAKOUT, pattern.breakout, chart.theme.text),
            (words::PATTERN_TARGET, pattern.target, chart.theme.up),
            (
                words::PATTERN_RULED_OUT,
                pattern.invalidation,
                chart.theme.down,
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
                &chart.locale().words.fill(
                    name,
                    &[("price", &chart.locale().numbers.text(level, decimals))],
                ),
                Point::new(plot.right() - 6.0, y - 3.0),
                TextStyle {
                    color,
                    size: chart.text_px(),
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
#[path = "overlay_tests.rs"]
mod tests;
