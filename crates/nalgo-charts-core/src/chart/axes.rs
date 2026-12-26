//! Grid, watermark, price and time axes and the crosshair.

use super::{Chart, Frame};
use crate::locale::words;
use crate::paint::{Align, Baseline, Painter, Point, Stroke, TextStyle};
use crate::scale::Reading;

/// Least gap between two time labels, in pixels.
const TIME_GAP_PX: f64 = 72.0;
/// Least space between the texts of two time labels, in pixels.
const TIME_PAD_PX: f64 = 14.0;
/// Bars between time labels, smallest first.
const TIME_STEPS: [usize; 14] = [1, 2, 3, 5, 10, 15, 20, 30, 60, 75, 120, 250, 500, 1000];
/// Left end of the text on the price axis, from the axis.
pub(crate) const LABEL_X: f64 = 6.0;
/// Opacity of the watermark, its largest size, the step its size takes and the share of the plot
/// it may fill.
const WATERMARK_ALPHA: f64 = 0.07;
const WATERMARK_PX: f64 = 44.0;
const WATERMARK_STEP: f64 = 4.0;
const WATERMARK_SHARE: f64 = 0.6;
/// A label of the time axis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TimeLabel {
    /// Its middle in pixels.
    pub(crate) x: f64,
    pub(crate) text: String,
    /// Whether it starts a new date, which stands out from the labels between.
    pub(crate) date: bool,
}

impl Chart {
    /// Decimals a price of the instrument shows, as its tick has them.
    pub fn decimals(&self) -> usize {
        self.terms.decimals() as usize
    }

    // Bars between time labels at the current zoom
    fn time_step(&self) -> usize {
        let bar = self.view.bar_space();
        let wide = self.time_label_width();
        let gap = TIME_GAP_PX.max(wide + TIME_PAD_PX);
        TIME_STEPS
            .iter()
            .copied()
            .find(|k| *k as f64 * bar >= gap)
            .unwrap_or(2000)
    }

    pub(crate) fn draw_grid(&self, p: &mut dyn Painter, frame: &Frame, labels: &[TimeLabel]) {
        let plot = frame.layout.plot;
        let look = self.look.grid;
        let grid = Stroke {
            color: self.theme.grid,
            width: 1.0,
            dash: look.dash,
        };
        let ticks = if look.horizontal {
            frame.price.ticks().0
        } else {
            Vec::new()
        };
        for t in ticks {
            let y = frame.price.y_of(t).round() + 0.5;
            p.stroke_path(&[Point::new(plot.x, y), Point::new(plot.right(), y)], grid);
        }
        let bottom = frame.layout.time_axis.y;
        for x in labels.iter().map(|l| l.x).filter(|_| look.vertical) {
            if x < plot.x || x > plot.right() {
                continue;
            }
            p.stroke_path(&[Point::new(x, plot.y), Point::new(x, bottom)], grid);
        }
    }

    /// A line where each session begins, on timeframes under a day.
    pub(crate) fn draw_session_lines(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some((from, to)) = frame.visible.filter(|_| self.look.grid.sessions) else {
            return;
        };
        if self.bars.period_ms() >= crate::bars::DAY_MS {
            return;
        }
        let plot = frame.layout.plot;
        let color = self.look.colors.session.unwrap_or(self.theme.grid);
        let half = self.view.bar_space() / 2.0;
        for i in from.max(1)..=to {
            let (Some(before), Some(bar)) = (self.bars.get(i - 1), self.bars.get(i)) else {
                continue;
            };
            let x = self.x_at(frame, i as f64) - half;
            if self.new_session(before.time, bar.time) && x >= plot.x && x <= plot.right() {
                p.stroke_path(
                    &[
                        Point::new(x, plot.y),
                        Point::new(x, frame.layout.time_axis.y),
                    ],
                    Stroke::dashed(color, 1.0),
                );
            }
        }
    }

    pub(crate) fn draw_watermark(&self, p: &mut dyn Painter, frame: &Frame) {
        let text = self.look.watermark.as_str();
        let plot = frame.layout.plot;
        if text.is_empty() {
            return;
        }
        let one = p.measure_text(text, 1.0).max(f64::MIN_POSITIVE);
        let fits = (plot.width * WATERMARK_SHARE / one).min(WATERMARK_PX);
        // Whole steps, so a pane being resized reuses the glyphs it has
        let size = (fits / WATERMARK_STEP).floor() * WATERMARK_STEP;
        if size < self.text_px() {
            return;
        }
        p.text(
            text,
            Point::new(plot.x + plot.width / 2.0, plot.y + plot.height / 2.0),
            TextStyle {
                color: self.theme.text.with_alpha(WATERMARK_ALPHA),
                size,
                align: Align::Center,
                baseline: Baseline::Middle,
            },
        );
    }

    pub(crate) fn time_labels(&self, frame: &Frame) -> Vec<TimeLabel> {
        let Some((from, to)) = frame.visible else {
            return Vec::new();
        };
        let step = self.time_step();
        // Labels keep their bars when older bars load in front, and one either side of the screen
        // is kept so its text slides out instead of vanishing
        let phase = self.prepended % step;
        let first = from + (phase + step - from % step) % step;
        let start = first.checked_sub(step).unwrap_or(first);
        let end = (to + step).min(self.bars.len().saturating_sub(1));
        (start..=end)
            .step_by(step)
            .filter_map(|i| {
                let time = self.bars.get(i)?.time;
                let prev = i
                    .checked_sub(step)
                    .and_then(|j| self.bars.get(j))
                    .map(|b| b.time);
                let (text, date) = self.axis_time(time, prev);
                Some(TimeLabel {
                    x: self.bar_x(frame, i),
                    text,
                    date,
                })
            })
            .collect()
    }

    pub(crate) fn draw_axis_labels(
        &self,
        p: &mut dyn Painter,
        frame: &Frame,
        labels: &[TimeLabel],
    ) {
        let axis = frame.layout.axis;
        let line = Stroke::solid(self.theme.grid, 1.0);
        p.fill_rect(axis, self.theme.bg);
        p.fill_rect(frame.layout.time_axis, self.theme.bg);
        let edge = if self.look.axis.left {
            axis.right()
        } else {
            axis.x
        };
        p.stroke_path(
            &[Point::new(edge, 0.0), Point::new(edge, axis.bottom())],
            line,
        );
        let ta = frame.layout.time_axis;
        p.stroke_path(&[Point::new(0.0, ta.y), Point::new(self.width, ta.y)], line);
        let muted = |align, baseline| TextStyle {
            color: self.axis_text(),
            size: self.text_px(),
            align,
            baseline,
        };
        let (ticks, decimals) = frame.price.ticks();
        let decimals = match frame.price.reads.kind {
            Reading::Percent | Reading::Index => decimals as usize,
            Reading::Plain | Reading::Unit => {
                (decimals as usize).max(self.tag_decimals(&frame.price).min(2))
            }
        };
        let mut text = String::new();
        for t in ticks {
            let y = frame.price.y_of(t);
            if y < 8.0 || y > frame.layout.plot.bottom() - 6.0 {
                continue;
            }
            text.clear();
            self.push_label(&frame.price, t, decimals, &mut text);
            p.text(
                &text,
                Point::new(axis.x + LABEL_X, y),
                muted(Align::Left, Baseline::Middle),
            );
        }
        for ((_, rect), scale) in frame.layout.panes.iter().zip(&frame.panes) {
            let (ticks, decimals) = scale.ticks();
            for t in ticks {
                let y = scale.y_of(t);
                if y < rect.y + 8.0 || y > rect.bottom() - 6.0 {
                    continue;
                }
                let text = self.locale.numbers.text(t, decimals as usize);
                p.text(
                    &text,
                    Point::new(axis.x + LABEL_X, y),
                    muted(Align::Left, Baseline::Middle),
                );
            }
        }
        p.clip(ta);
        for label in labels {
            let style = muted(Align::Center, Baseline::Middle);
            // Dates stand out from the clock times between them
            let color = if label.date {
                self.theme.text
            } else {
                style.color
            };
            p.text(
                &label.text,
                Point::new(label.x, ta.y + ta.height / 2.0),
                TextStyle { color, ..style },
            );
        }
        p.unclip();
        if let Some(button) = self.auto_button(&frame.layout) {
            // Over a time label that reaches this far
            p.fill_rect(button, self.theme.bg);
            p.text(
                self.locale.words.text(words::AUTO),
                Point::new(
                    button.x + button.width / 2.0,
                    button.y + button.height / 2.0,
                ),
                TextStyle {
                    color: self.theme.accent,
                    size: self.text_px(),
                    align: Align::Center,
                    baseline: Baseline::Middle,
                },
            );
        }
    }

    pub(crate) fn draw_crosshair(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some(at) = self.crosshair else {
            return;
        };
        let plot = frame.layout.plot;
        let index = self.bar_at(frame, at.x);
        let x = self.x_at(frame, index as f64);
        let x = usize::try_from(index).map_or(x, |i| self.bar_x(frame, i));
        let stroke = self.crosshair_stroke();
        let bottom = frame.layout.time_axis.y;
        let y = self.crosshair_row(frame, index, at);
        p.stroke_path(&[Point::new(x, 0.0), Point::new(x, bottom)], stroke);
        p.stroke_path(
            &[Point::new(plot.x, y), Point::new(plot.right(), y)],
            stroke,
        );
        let scale = frame
            .layout
            .panes
            .iter()
            .zip(&frame.panes)
            .find(|((_, r), _)| r.contains(at))
            .map_or(frame.price, |(_, s)| *s);
        let value = self.price_text(&scale, scale.value_at(y), self.tag_decimals(&scale));
        let (back, text) = self.tag_colors();
        self.tag(p, frame, y, &value, back, text);
        if let Some(time) = self.bars.time_of_index(index) {
            self.time_tag(p, frame, x, time, back, text);
        }
    }
}
