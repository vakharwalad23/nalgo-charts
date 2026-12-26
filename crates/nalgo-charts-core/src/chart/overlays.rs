//! Indicator plots, fills, levels and markers, and the drawings, on their pane.

use super::{Chart, Frame, Layer};
use crate::indicators::{Indicator, LineStyle, MarkerAt, MarkerShape, PlotStyle};
use crate::paint::{Align, Baseline, Dash, Painter, Point, Rect, Stroke, TextStyle};
use crate::scale::Scale;

const MARKER: f64 = 5.0;

fn dash(style: LineStyle) -> Dash {
    match style {
        LineStyle::Solid => Dash::Solid,
        LineStyle::Dashed => Dash::Dashed,
        LineStyle::Dotted => Dash::Dotted,
    }
}

// Fills the polygon along the upper edge and back along the lower one, then empties both
fn band(
    p: &mut dyn Painter,
    upper: &mut Vec<Point>,
    lower: &mut Vec<Point>,
    color: Option<crate::paint::Rgba>,
    opacity: f64,
) {
    if let Some(color) = color
        && upper.len() > 1
    {
        upper.extend(lower.iter().rev());
        p.fill_path(upper, color.with_alpha(opacity));
    }
    upper.clear();
    lower.clear();
}

impl Chart {
    // One bar either side of the screen so lines run off the edges
    fn span(&self, frame: &Frame) -> Option<(usize, usize)> {
        let (from, to) = frame.visible?;
        let last = self.bars.len().checked_sub(1)?;
        let (from, to) = (from.saturating_sub(1), (to + 1).min(last));
        match frame.layer {
            Layer::Full | Layer::Body => Some((from, to)),
            Layer::Base => (from < last).then(|| (from, to.min(last - 1))),
            // The bar before the newest anchors the live segment of lines and fills
            Layer::Live => (to == last).then(|| (last.saturating_sub(1), last)),
            Layer::Overlay | Layer::Top | Layer::Pointer => None,
        }
    }

    // Whether a layer draws a bar's own marks (columns, markers, backgrounds); the live layer
    // reads the bar before the newest only to start its segment
    fn owns(&self, frame: &Frame, i: usize) -> bool {
        frame.layer != Layer::Live || i + 1 >= self.bars.len()
    }

    fn x(&self, frame: &Frame, i: usize) -> f64 {
        self.x_at(frame, i as f64)
    }

    pub(crate) fn draw_backgrounds(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        ind: &Indicator,
        rect: Rect,
    ) {
        let Some((from, to)) = self.span(frame) else {
            return;
        };
        let bar = self.view.bar_space();
        for (k, bg) in ind.plan().backgrounds.iter().enumerate() {
            for i in (from..=to).filter(|i| self.owns(frame, *i)) {
                let Some(color) = ind.row(i).and_then(|r| r.background(k)) else {
                    continue;
                };
                let x = self.x(frame, i);
                p.fill_rect(
                    Rect::new(x - bar / 2.0, rect.y, bar, rect.height),
                    color.with_alpha(bg.opacity),
                );
            }
        }
    }

    pub(crate) fn draw_indicator(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        ind: &Indicator,
        scale: &Scale,
        rect: Rect,
    ) {
        // Levels show whenever a full frame draws the pane; only the base layer draws them
        let any_bars = frame.visible.is_some() && !self.bars.is_empty();
        let span = self.span(frame);
        let s = ind.plan();
        let (from, to) = span.unwrap_or((1, 0));
        let width = (to + 2).saturating_sub(from);
        let mut upper: Vec<Point> = Vec::with_capacity(width * 2);
        let mut lower: Vec<Point> = Vec::with_capacity(width);
        for (k, fill) in s.fills.iter().enumerate() {
            // Neighbouring bars of one color join into one band polygon instead of a quad each
            let mut run: Option<(crate::paint::Rgba, usize)> = None;
            for i in from..to {
                let (Some(a), Some(b)) = (
                    ind.drawn_row(i).and_then(|r| r.fill(k)),
                    ind.drawn_row(i + 1).and_then(|r| r.fill(k)),
                ) else {
                    continue;
                };
                let color = b.2;
                if run.is_some_and(|(c, end)| c != color || end != i) {
                    band(p, &mut upper, &mut lower, run.map(|(c, _)| c), fill.opacity);
                }
                if upper.is_empty() {
                    let x0 = self.x(frame, i);
                    upper.push(Point::new(x0, scale.y_of(a.0)));
                    lower.push(Point::new(x0, scale.y_of(a.1)));
                }
                let x1 = self.x(frame, i + 1);
                upper.push(Point::new(x1, scale.y_of(b.0)));
                lower.push(Point::new(x1, scale.y_of(b.1)));
                run = Some((color, i + 1));
            }
            band(p, &mut upper, &mut lower, run.map(|(c, _)| c), fill.opacity);
        }
        for h in s.hlines.iter().filter(|_| any_bars && frame.layer.base()) {
            let y = scale.y_of(h.value);
            p.stroke_path(
                &[Point::new(rect.x, y), Point::new(rect.right(), y)],
                Stroke {
                    color: h.color,
                    width: 1.0,
                    dash: dash(h.style),
                },
            );
        }
        let Some((from, to)) = span else {
            return;
        };
        for (k, plot) in s.plots.iter().enumerate() {
            self.draw_plot(
                p,
                frame,
                ind,
                k,
                plot.style,
                f64::from(plot.width),
                scale,
                (from, to),
            );
        }
        self.draw_markers(p, frame, ind, scale, rect, (from, to));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_plot(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        ind: &Indicator,
        k: usize,
        style: PlotStyle,
        width: f64,
        scale: &Scale,
        (from, to): (usize, usize),
    ) {
        let base = scale.y_of(0.0);
        let bar = self.view.bar_space();
        let mut run: Vec<Point> = Vec::with_capacity((to - from + 1) * 2);
        let mut run_color = None;
        let flush = |p: &mut dyn Painter, run: &mut Vec<Point>, color| {
            if let Some(color) = color
                && run.len() > 1
            {
                p.stroke_path(run, Stroke::solid(color, width));
            }
            run.clear();
        };
        for i in from..=to {
            let value = ind.drawn_value(k, i);
            let color = ind.plot_color(k, i);
            let (Some(v), Some(color)) = (value, color) else {
                flush(p, &mut run, run_color);
                continue;
            };
            let (x, y) = (self.x(frame, i), scale.y_of(v));
            let own = self.owns(frame, i);
            match style {
                PlotStyle::Line | PlotStyle::Step | PlotStyle::Area => {
                    // A color change starts a new run so each segment takes its bar's color
                    if run_color != Some(color) {
                        let last = run.last().copied();
                        flush(p, &mut run, run_color);
                        run.extend(last);
                        run_color = Some(color);
                    }
                    if style == PlotStyle::Step
                        && let Some(prev) = run.last().copied()
                    {
                        run.push(Point::new(x, prev.y));
                    }
                    if style == PlotStyle::Area
                        && let Some(prev) = run.last().copied()
                    {
                        p.fill_path(
                            &[
                                prev,
                                Point::new(x, y),
                                Point::new(x, base),
                                Point::new(prev.x, base),
                            ],
                            color.with_alpha(0.15),
                        );
                    }
                    run.push(Point::new(x, y));
                }
                PlotStyle::Histogram if own => {
                    let x = self.bar_x(frame, i);
                    p.stroke_path(
                        &[Point::new(x, base), Point::new(x, y)],
                        Stroke::solid(color, width),
                    );
                }
                PlotStyle::Columns if own => {
                    p.fill_rect(
                        Rect::new(x - bar / 2.0, y.min(base), bar, (base - y).abs()),
                        color,
                    );
                }
                PlotStyle::Circles if own => {
                    p.fill_circle(Point::new(x, y), (width + 0.5).max(1.5), color)
                }
                PlotStyle::Crosses if own => {
                    let s = Stroke::solid(color, width);
                    p.stroke_path(
                        &[Point::new(x - 3.0, y - 3.0), Point::new(x + 3.0, y + 3.0)],
                        s,
                    );
                    p.stroke_path(
                        &[Point::new(x + 3.0, y - 3.0), Point::new(x - 3.0, y + 3.0)],
                        s,
                    );
                }
                PlotStyle::Histogram
                | PlotStyle::Columns
                | PlotStyle::Circles
                | PlotStyle::Crosses => {}
            }
        }
        flush(p, &mut run, run_color);
    }

    fn draw_markers(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        ind: &Indicator,
        scale: &Scale,
        rect: Rect,
        (from, to): (usize, usize),
    ) {
        let overlay = ind.overlay();
        for (k, m) in ind.plan().markers.iter().enumerate() {
            let above = m.at == MarkerAt::Above;
            for i in (from..=to).filter(|i| self.owns(frame, *i)) {
                let Some((v, color)) = ind.drawn_row(i).and_then(|r| r.marker(k)) else {
                    continue;
                };
                let x = self.x(frame, i);
                let mut y = scale.y_of(v);
                if !overlay && m.at != MarkerAt::Value {
                    y = if above {
                        rect.y + 8.0
                    } else {
                        rect.bottom() - 8.0
                    };
                } else if m.at != MarkerAt::Value {
                    y += if above { -MARKER * 2.0 } else { MARKER * 2.0 };
                }
                match m.shape {
                    MarkerShape::TriangleUp => p.fill_path(
                        &[
                            Point::new(x, y - MARKER),
                            Point::new(x + MARKER, y + MARKER),
                            Point::new(x - MARKER, y + MARKER),
                        ],
                        color,
                    ),
                    MarkerShape::TriangleDown => p.fill_path(
                        &[
                            Point::new(x, y + MARKER),
                            Point::new(x + MARKER, y - MARKER),
                            Point::new(x - MARKER, y - MARKER),
                        ],
                        color,
                    ),
                    MarkerShape::Circle => p.fill_circle(Point::new(x, y), MARKER - 1.0, color),
                    MarkerShape::Square => p.fill_rect(
                        Rect::new(
                            x - MARKER + 1.0,
                            y - MARKER + 1.0,
                            MARKER * 2.0 - 2.0,
                            MARKER * 2.0 - 2.0,
                        ),
                        color,
                    ),
                    MarkerShape::Cross => {
                        let s = Stroke::solid(color, 1.0);
                        p.stroke_path(
                            &[
                                Point::new(x - MARKER, y - MARKER),
                                Point::new(x + MARKER, y + MARKER),
                            ],
                            s,
                        );
                        p.stroke_path(
                            &[
                                Point::new(x + MARKER, y - MARKER),
                                Point::new(x - MARKER, y + MARKER),
                            ],
                            s,
                        );
                    }
                    MarkerShape::Label => {}
                }
                if !m.text.is_empty() {
                    let (ty, baseline) = if above {
                        (y - MARKER - 2.0, Baseline::Bottom)
                    } else {
                        (y + MARKER + 2.0, Baseline::Top)
                    };
                    p.text(
                        &m.text,
                        Point::new(x, ty),
                        TextStyle {
                            color,
                            size: self.text_px(),
                            align: Align::Center,
                            baseline,
                        },
                    );
                }
            }
        }
    }
}
