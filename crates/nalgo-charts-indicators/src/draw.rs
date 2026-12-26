//! Indicator plots, fills, levels and markers on their pane.

use nalgo_charts_core::chart::{Chart, Frame, Layer};
use nalgo_charts_core::paint::{Align, Baseline, Dash, Painter, Point, Rect, Stroke, TextStyle};
use nalgo_charts_core::scale::Scale;

use crate::{Indicator, LineStyle, MarkerAt, MarkerShape, PlotStyle};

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
    color: Option<nalgo_charts_core::paint::Rgba>,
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

// One bar either side of the screen so lines run off the edges
fn span(chart: &Chart, frame: &Frame) -> Option<(usize, usize)> {
    let (from, to) = frame.visible?;
    let last = chart.bars().len().checked_sub(1)?;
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
fn owns(chart: &Chart, frame: &Frame, i: usize) -> bool {
    frame.layer != Layer::Live || i + 1 >= chart.bars().len()
}

pub(super) fn draw_backgrounds(
    chart: &Chart,
    p: &mut dyn Painter,
    frame: &Frame,
    ind: &Indicator,
    rect: Rect,
) {
    let Some((from, to)) = span(chart, frame) else {
        return;
    };
    let (bar, x_of) = (chart.view().bar_space(), chart.xs_at(frame));
    for (k, bg) in ind.plan().backgrounds.iter().enumerate() {
        for i in (from..=to).filter(|i| owns(chart, frame, *i)) {
            let Some(color) = ind.row(i).and_then(|r| r.background(k)) else {
                continue;
            };
            let x = x_of(i as f64);
            p.fill_rect(
                Rect::new(x - bar / 2.0, rect.y, bar, rect.height),
                color.with_alpha(bg.opacity),
            );
        }
    }
}

pub(super) fn draw_indicator(
    chart: &Chart,
    p: &mut dyn Painter,
    frame: &Frame,
    ind: &Indicator,
    scale: &Scale,
    rect: Rect,
) {
    // Levels show whenever a full frame draws the pane; only the base layer draws them
    let x_of = chart.xs_at(frame);
    let any_bars = frame.visible.is_some() && !chart.bars().is_empty();
    let span = span(chart, frame);
    let s = ind.plan();
    let (from, to) = span.unwrap_or((1, 0));
    let width = (to + 2).saturating_sub(from);
    let mut upper: Vec<Point> = Vec::with_capacity(width * 2);
    let mut lower: Vec<Point> = Vec::with_capacity(width);
    for (k, fill) in s.fills.iter().enumerate() {
        // Neighbouring bars of one color join into one band polygon instead of a quad each
        let mut run: Option<(nalgo_charts_core::paint::Rgba, usize)> = None;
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
                let x0 = x_of(i as f64);
                upper.push(Point::new(x0, scale.y_of(a.0)));
                lower.push(Point::new(x0, scale.y_of(a.1)));
            }
            let x1 = x_of((i + 1) as f64);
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
        draw_plot(
            chart,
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
    draw_markers(chart, p, frame, ind, scale, rect, (from, to));
}

#[allow(clippy::too_many_arguments)]
fn draw_plot(
    chart: &Chart,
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
    let bar = chart.view().bar_space();
    let (x_of, bar_x) = (chart.xs_at(frame), chart.bar_xs(frame));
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
        let (x, y) = (x_of(i as f64), scale.y_of(v));
        let own = owns(chart, frame, i);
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
                let x = bar_x(i);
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
            PlotStyle::Histogram | PlotStyle::Columns | PlotStyle::Circles | PlotStyle::Crosses => {
            }
        }
    }
    flush(p, &mut run, run_color);
}

fn draw_markers(
    chart: &Chart,
    p: &mut dyn Painter,
    frame: &Frame,
    ind: &Indicator,
    scale: &Scale,
    rect: Rect,
    (from, to): (usize, usize),
) {
    let (overlay, x_of) = (ind.overlay(), chart.xs_at(frame));
    for (k, m) in ind.plan().markers.iter().enumerate() {
        let above = m.at == MarkerAt::Above;
        for i in (from..=to).filter(|i| owns(chart, frame, *i)) {
            let Some((v, color)) = ind.drawn_row(i).and_then(|r| r.marker(k)) else {
                continue;
            };
            let x = x_of(i as f64);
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
                        size: chart.text_px(),
                        align: Align::Center,
                        baseline,
                    },
                );
            }
        }
    }
}
