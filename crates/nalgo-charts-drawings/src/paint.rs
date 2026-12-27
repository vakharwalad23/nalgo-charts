//! Drawings on the price pane: saved ones, the draft being placed and a brush stroke in progress.

use nalgo_charts_core::chart::{Chart, Frame, TAG_RADIUS, ink_on};
use nalgo_charts_core::locale::words;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Rect, Rgba, Stroke, TextStyle};

use super::placing::point_at;
use super::{
    DrawingStyle, DrawingTool, Drawings, Held, Ink, OWN_LEVEL, Prim, SavedDrawing, Sketch, handles,
    level_color, pill_box, prims,
};

/// Opacity of a position tool's target and stop zones.
const ZONE_ALPHA: f64 = 0.18;
/// Opacity of a filled shape and of the tint between two levels.
const FILL_ALPHA: f64 = 0.12;
const BAND_ALPHA: f64 = 0.10;
/// Width a line gains under the mouse, and a path without handles while it is selected.
const MARKED_PX: f64 = 1.0;
/// Width from which the middle of a chart is clear of its legend.
const WIDE_PX: f64 = 720.0;
/// Radius of a handle for a mouse and for a finger, and the width of its ring.
const HANDLE_PX: (f64, f64) = (5.0, 7.0);
const HANDLE_RING_PX: f64 = 1.5;
const HANDLE_FILL: Rgba = Rgba::rgb(255, 255, 255);

impl Drawings {
    /// What a drawing looks like: its tool's pieces less what its style hides.
    pub(super) fn drawing_pieces(
        &self,
        chart: &Chart,
        frame: &Frame,
        d: &SavedDrawing,
    ) -> Vec<Prim> {
        let pixels = self.drawing_pixels(chart, frame, d);
        let values: Vec<f64> = d.points.iter().map(|q| q.value).collect();
        let (bars, span_ms) = match (d.points.first(), d.points.last()) {
            (Some(a), Some(b)) => (
                (chart.bars().index_of_time(b.timestamp) - chart.bars().index_of_time(a.timestamp))
                    .round() as i64,
                b.timestamp - a.timestamp,
            ),
            _ => (0, 0),
        };
        let trail = if d.tool == DrawingTool::AnchoredVwap {
            self.vwap_trail(chart, frame, d)
        } else {
            Vec::new()
        };
        let mut pieces = prims(&Sketch {
            tool: d.tool,
            text: d.text.as_deref(),
            pixels: &pixels,
            values: &values,
            bars,
            span_ms,
            trail: &trail,
            plot: frame.layout.plot,
            decimals: chart.terms().decimals() as usize,
            locale: chart.locale(),
        });
        let (fill, labels) = (d.style.fill != Some(false), d.style.labels != Some(false));
        let written = d.tool.has_text();
        pieces.retain(|piece| match piece {
            Prim::Fill(_) | Prim::Zone(..) | Prim::Band(..) => fill,
            Prim::Label(..) | Prim::Pill(..) => labels || written,
            Prim::Line(..) | Prim::Level(..) | Prim::Path(_) | Prim::Mark(..) | Prim::Note(..) => {
                true
            }
        });
        if d.tool == DrawingTool::HorizontalStraightLine {
            self.clear_legend(chart, &mut pieces, frame.layout.plot);
        }
        pieces
    }

    // Moves the label of a level out from under the legend: to the middle of a wide chart, which a
    // side panel leaves in view, and to the right end of a narrow one, where the legend is as wide
    fn clear_legend(&self, chart: &Chart, pieces: &mut [Prim], plot: Rect) {
        let end = chart.legend_end(plot);
        for piece in pieces {
            if let Prim::Note(_, at, align) = piece
                && at.y - chart.text_px() < end
            {
                (at.x, *align) = if plot.width >= WIDE_PX {
                    (plot.x + plot.width / 2.0, Align::Left)
                } else {
                    (plot.right() - (at.x - plot.x), Align::Right)
                };
            }
        }
    }

    // The color of a drawing's lines: its own, or the way it went for a measure
    fn drawing_color(&self, chart: &Chart, d: &SavedDrawing) -> Rgba {
        let measures = matches!(d.tool, DrawingTool::Measure | DrawingTool::PriceRange);
        d.style.color.unwrap_or(match d.points.as_slice() {
            [a, b, ..] if measures && b.value < a.value => chart.theme.down,
            _ if measures => chart.theme.up,
            _ => chart.theme.accent,
        })
    }

    fn drawing_ink(&self, chart: &Chart, d: &SavedDrawing, own: Rgba, ink: Ink) -> Rgba {
        match ink {
            Ink::Own => own,
            Ink::Up => chart.theme.up,
            Ink::Down => chart.theme.down,
            Ink::Text => d.style.color.unwrap_or(chart.theme.text),
            Ink::Level(place) => d.style.color.unwrap_or_else(|| level_color(place)),
        }
    }

    pub(super) fn drawing_stroke(&self, d: &SavedDrawing, color: Rgba) -> Stroke {
        let marked = self.hovered.as_deref() == Some(d.id.as_str());
        Stroke {
            color,
            width: d.style.width.unwrap_or(1.0) + if marked { MARKED_PX } else { 0.0 },
            dash: d
                .style
                .dash
                .unwrap_or(nalgo_charts_core::paint::Dash::Solid),
        }
    }

    fn draw_drawing(
        &self,
        chart: &Chart,
        p: &mut dyn Painter,
        frame: &Frame,
        d: &SavedDrawing,
        selected: bool,
    ) {
        let own = self.drawing_color(chart, d);
        let size = chart.text_px();
        let stroke = |color| self.drawing_stroke(d, color);
        let write = |p: &mut dyn Painter, text: &str, at, align, baseline, color| {
            let style = TextStyle {
                color,
                size,
                align,
                baseline,
            };
            p.text(text, at, style);
        };
        for piece in self.drawing_pieces(chart, frame, d) {
            match piece {
                Prim::Line(a, b) => p.stroke_path(&[a, b], stroke(own)),
                Prim::Level(a, b, place) => {
                    let color = self.drawing_ink(chart, d, own, Ink::Level(place));
                    p.stroke_path(&[a, b], stroke(color));
                }
                Prim::Path(points) => {
                    let mut stroke = stroke(own);
                    let bare = d.tool == DrawingTool::Brush;
                    if selected && bare && self.hovered.as_deref() != Some(d.id.as_str()) {
                        stroke.width += MARKED_PX;
                    }
                    p.stroke_path(&points, stroke);
                }
                Prim::Fill(points) => p.fill_path(&points, own.with_alpha(FILL_ALPHA)),
                Prim::Zone(points, up) => {
                    let tone = if up { chart.theme.up } else { chart.theme.down };
                    p.fill_path(&points, tone.with_alpha(ZONE_ALPHA));
                }
                Prim::Band(points, place) => {
                    let color = if place == OWN_LEVEL {
                        own
                    } else {
                        self.drawing_ink(chart, d, own, Ink::Level(place))
                    };
                    p.fill_path(&points, color.with_alpha(BAND_ALPHA));
                }
                Prim::Mark(points, ink) => {
                    let color = d
                        .style
                        .color
                        .unwrap_or(self.drawing_ink(chart, d, own, ink));
                    p.fill_path(&points, color);
                }
                Prim::Note(text, at, align) => {
                    let color = self.drawing_ink(chart, d, own, Ink::Text);
                    write(p, &text, at, align, Baseline::Bottom, color);
                }
                Prim::Label(text, at, align, ink) => {
                    let color = self.drawing_ink(chart, d, own, ink);
                    write(p, &text, at, align, Baseline::Bottom, color);
                }
                Prim::Pill(text, at, ink) => {
                    let back = self.drawing_ink(chart, d, own, ink);
                    p.fill_round_rect(pill_box(&text, at, size), TAG_RADIUS, back);
                    write(p, &text, at, Align::Center, Baseline::Middle, ink_on(back));
                }
            }
        }
        if !selected || d.locked {
            return;
        }
        let radius = if chart.coarse() {
            HANDLE_PX.1
        } else {
            HANDLE_PX.0
        };
        for h in handles(d.tool, &self.drawing_pixels(chart, frame, d)) {
            p.fill_circle(h.at, radius, Rgba { a: 255, ..own });
            p.fill_circle(h.at, radius - HANDLE_RING_PX, HANDLE_FILL);
        }
    }

    pub(super) fn draw_drawings(&self, chart: &Chart, p: &mut dyn Painter, frame: &Frame) {
        for d in self.shown_drawings() {
            let selected = self.selected.as_deref() == Some(d.id.as_str());
            self.draw_drawing(chart, p, frame, d, selected);
        }
        if let Some(draft) = &self.draft {
            let mut points = draft.points.clone();
            if let Some(at) = chart.crosshair()
                && let Some(q) = point_at(chart, frame, at)
            {
                points.push(q);
            }
            let preview = SavedDrawing {
                id: String::new(),
                tool: draft.tool,
                points,
                text: draft
                    .tool
                    .has_text()
                    .then(|| chart.locale().words.text(words::NOTE).to_owned()),
                style: self.next_style,
                locked: false,
            };
            self.draw_drawing(chart, p, frame, &preview, true);
        }
        if let Some(Held::Brush(stroke)) = &self.held {
            let DrawingStyle {
                color, width, dash, ..
            } = self.next_style;
            let stroke_as = Stroke {
                color: color.unwrap_or(chart.theme.accent),
                width: width.unwrap_or(1.0),
                dash: dash.unwrap_or(nalgo_charts_core::paint::Dash::Solid),
            };
            p.stroke_path(stroke, stroke_as);
        }
    }

    /// The drawings, or none while they are hidden.
    pub(super) fn shown_drawings(&self) -> &[SavedDrawing] {
        if self.hidden { &[] } else { &self.list }
    }

    /// Prices and times of the selected drawing's points on the axes.
    pub(super) fn draw_drawing_tags(&self, chart: &Chart, p: &mut dyn Painter, frame: &Frame) {
        let selected = self.shown_drawings().iter().find(|d| {
            self.selected.as_deref() == Some(d.id.as_str()) && d.tool != DrawingTool::Brush
        });
        let Some(d) = selected else {
            return;
        };
        let plot = frame.layout.plot;
        let (back, text) = (chart.theme.line, chart.theme.accent);
        let pixels = self.drawing_pixels(chart, frame, d);
        for (k, (at, point)) in pixels.iter().zip(&d.points).enumerate() {
            let earlier = d.points.get(..k).unwrap_or_default();
            let new_price = !earlier.iter().any(|q| q.value == point.value);
            if !matches!(
                d.tool,
                DrawingTool::VerticalStraightLine | DrawingTool::AnchoredVwap
            ) && new_price
                && at.y >= 0.0
                && at.y <= plot.bottom()
            {
                let decimals = chart.tag_decimals(&frame.price);
                let value = chart.price_text(&frame.price, point.value, decimals);
                chart.tag(p, frame, at.y, &value, back, text);
            }
            let new_time = !earlier.iter().any(|q| q.timestamp == point.timestamp);
            if d.tool != DrawingTool::HorizontalStraightLine
                && new_time
                && at.x >= plot.x
                && at.x <= plot.right()
            {
                chart.time_tag(p, frame, at.x, point.timestamp, back, text);
            }
        }
    }
}
