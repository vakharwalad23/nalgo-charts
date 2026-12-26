//! One frame: background, bands, volume, candles, indicators, chart patterns, drawings, trade
//! marks and lines, axes and the crosshair, in that order.

use super::frame::VOLUME_SHARE;
use super::tags::TAG_RADIUS;
use super::{Chart, Frame, Layer};
use crate::paint::{Align, Baseline, Painter, Point, Rect, Stroke, TextStyle};
use crate::plugin::Place;
use crate::trading::LineStatus;

impl Chart {
    /// Draws a frame and returns its layout and scales.
    pub fn render(&self, p: &mut dyn Painter) -> Frame {
        self.render_layer(p, Layer::Full)
    }

    /// Draws one part of a frame and returns the layout and scales it used. Base, live, overlay,
    /// top and pointer drawn one after another over each other show the same chart as a full
    /// frame.
    pub fn render_layer(&self, p: &mut dyn Painter, layer: Layer) -> Frame {
        let mut frame = self.frame();
        self.render_with(p, &frame, layer);
        frame.layer = layer;
        frame
    }

    /// Draws one part of a frame with the layout and scales of `frame()` taken earlier in the
    /// same state, so a host drawing several layers fits the scales once.
    pub fn render_with(&self, p: &mut dyn Painter, frame: &Frame, layer: Layer) {
        let frame = Frame {
            layer,
            ..frame.clone()
        };
        if layer.bars() {
            self.draw_scene(p, &frame);
        } else if layer == Layer::Overlay {
            p.clip(frame.layout.plot);
            self.draw_patterns(p, &frame);
            self.draw_drawings(p, &frame);
            self.draw_trade_marks(p, &frame);
            p.unclip();
        } else if layer == Layer::Top {
            self.draw_top(p, &frame);
        }
        if layer.pointer() {
            self.draw_crosshair(p, &frame);
            self.draw_legend(p, &frame);
            self.draw_replay_marker(p, &frame);
        }
    }

    fn draw_scene(&self, p: &mut dyn Painter, frame: &Frame) {
        let base = frame.layer.base();
        let plot = frame.layout.plot;
        // Built once: the grid and the time axis both place them
        let labels = if base {
            self.time_labels(frame)
        } else {
            Vec::new()
        };
        if base {
            p.fill_rect(Rect::new(0.0, 0.0, self.width, self.height), self.theme.bg);
            self.draw_watermark(p, frame);
            self.draw_grid(p, frame, &labels);
            self.draw_session_lines(p, frame);
        }
        p.clip(plot);
        if self.settings.bands && base {
            self.draw_bands(p, frame);
        }
        for ind in self
            .indicators
            .values()
            .filter(|i| i.visible && i.overlay())
        {
            self.draw_backgrounds(p, frame, ind, plot);
        }
        if self.settings.volume {
            self.draw_volume(p, frame);
        }
        self.paint_plugins(frame, Place::UnderBars, p);
        self.draw_series(p, frame);
        if base {
            self.draw_compares(p, frame);
        }
        for ind in self
            .indicators
            .values()
            .filter(|i| i.visible && i.overlay())
        {
            self.draw_indicator(p, frame, ind, &frame.price, plot);
        }
        // Only a single pass draws the layers above the bars here; layered hosts draw them later
        let single = frame.layer.overlay() && frame.layer.top();
        if single {
            self.draw_patterns(p, frame);
            self.draw_drawings(p, frame);
            self.draw_trade_marks(p, frame);
            self.draw_top_lines(p, frame);
        }
        p.unclip();
        for ((id, rect), scale) in frame.layout.panes.iter().zip(&frame.panes) {
            let Some(ind) = self.indicators.get(id) else {
                continue;
            };
            if base {
                p.stroke_path(
                    &[Point::new(0.0, rect.y), Point::new(self.width, rect.y)],
                    Stroke::solid(self.theme.grid, 1.0),
                );
            }
            p.clip(*rect);
            self.draw_backgrounds(p, frame, ind, *rect);
            self.draw_indicator(p, frame, ind, scale, *rect);
            p.unclip();
        }
        if base {
            self.draw_axis_labels(p, frame, &labels);
        }
        if single {
            self.draw_axis_tags(p, frame);
        }
    }

    // The top layer alone: the lines above the drawings, then the axis tags
    fn draw_top(&self, p: &mut dyn Painter, frame: &Frame) {
        p.clip(frame.layout.plot);
        self.draw_top_lines(p, frame);
        p.unclip();
        self.draw_axis_tags(p, frame);
    }

    fn draw_top_lines(&self, p: &mut dyn Painter, frame: &Frame) {
        self.draw_vwap_tails(p, frame);
        self.draw_level_lines(p, frame);
        self.draw_last_price(p, frame);
        self.draw_high_low(p, frame);
        self.draw_alerts(p, frame);
        self.draw_trade_lines(p, frame);
    }

    /// The bars of an index range a layer draws: the base stops before the newest bar, which
    /// the live layer draws alone.
    pub(crate) fn layer_bars(
        &self,
        frame: &Frame,
        (from, to): (usize, usize),
    ) -> Option<(usize, usize)> {
        let last = self.bars.len().checked_sub(1)?;
        match frame.layer {
            Layer::Full | Layer::Body => Some((from, to)),
            Layer::Base => (from < last).then(|| (from, to.min(last - 1))),
            Layer::Live => (to >= last).then_some((last, last)),
            Layer::Overlay | Layer::Top | Layer::Pointer => None,
        }
    }

    fn draw_bands(&self, p: &mut dyn Painter, frame: &Frame) {
        let plot = frame.layout.plot;
        let half = self.view.bar_space() / 2.0;
        // Right edge of the last label drawn, so labels of crowded bands never overprint
        let mut label_end = f64::NEG_INFINITY;
        for band in &self.placed {
            let x0 = self.x_of_time(frame, band.first) - half;
            let x1 = self.x_of_time(frame, band.last) + half;
            if x1 < plot.x || x0 > plot.right() {
                continue;
            }
            p.fill_rect(
                Rect::new(x0, plot.y, x1 - x0, plot.height),
                self.theme.accent.with_alpha(0.08),
            );
            let width = p.measure_text(&band.label, self.text_px());
            // A label wider than its band, or one running into the previous label, is left out
            if width + 8.0 > x1 - x0 || x0 + 4.0 < label_end {
                continue;
            }
            label_end = x0 + 4.0 + width + 8.0;
            // At the foot of the pane, so the legend rows at the top never cover it
            p.text(
                &band.label,
                Point::new(x0 + 4.0, plot.bottom() - 4.0),
                TextStyle {
                    color: self.theme.muted,
                    size: self.text_px(),
                    align: Align::Left,
                    baseline: Baseline::Bottom,
                },
            );
        }
    }

    fn draw_volume(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some(visible) = frame.visible else {
            return;
        };
        let most = self.volume_most(visible);
        let Some((from, to)) = self.layer_bars(frame, visible) else {
            return;
        };
        if most <= 0.0 {
            return;
        }
        let plot = frame.layout.plot;
        let tall = plot.height * VOLUME_SHARE;
        let body = self.body_width();
        for i in from..=to {
            let Some(b) = self.drawn_bar(i) else { break };
            let x = self.bar_x(frame, i);
            let h = (b.volume / most * tall).max(1.0);
            let c = &self.look.colors;
            let color = if b.close >= b.open {
                c.up_volume.unwrap_or(self.theme.up.with_alpha(0.35))
            } else {
                c.down_volume.unwrap_or(self.theme.down.with_alpha(0.35))
            };
            p.fill_rect(Rect::new(x - body / 2.0, plot.bottom() - h, body, h), color);
        }
    }

    /// The volume the bars on screen scale to, which every layer uses.
    pub(crate) fn volume_most(&self, visible: (usize, usize)) -> f64 {
        let most = |(from, to): (usize, usize)| {
            let bars = self.bars.as_slice().get(from..=to).unwrap_or_default();
            bars.iter().map(|b| b.volume).fold(0.0, f64::max)
        };
        let (closed, live) = self.live_split(Some(visible));
        let closed = closed.map_or(0.0, most);
        let live = live.map_or(0.0, |f| most((f, f)));
        // The forming bar raises the scale only in steps past the closed bars, like the price
        if closed > 0.0 {
            crate::scale::step_past(closed, live, closed * crate::scale::LIVE_STEP)
        } else {
            live
        }
    }

    fn draw_last_price(&self, p: &mut dyn Painter, frame: &Frame) {
        let Some(last) = self
            .drawn_last()
            .filter(|_| self.look.labels.last_price_line)
        else {
            return;
        };
        let y = frame.price.y_of(last.close);
        let color = if last.close >= last.open {
            self.theme.up
        } else {
            self.theme.down
        };
        let plot = frame.layout.plot;
        p.stroke_path(
            &[Point::new(plot.x, y), Point::new(plot.right(), y)],
            Stroke::dashed(color.with_alpha(0.7), 1.0),
        );
    }

    fn draw_trade_lines(&self, p: &mut dyn Painter, frame: &Frame) {
        let plot = frame.layout.plot;
        for line in self.lines.lines() {
            let y = frame.price.y_of(self.lines.shown_price(line));
            let color = self.tone(line.tone);
            let stroke = if line.status == LineStatus::Confirmed {
                Stroke::solid(color, 1.0)
            } else {
                Stroke::dashed(color, 1.0)
            };
            p.stroke_path(
                &[Point::new(plot.x, y), Point::new(plot.right(), y)],
                stroke,
            );
            let (label, buttons) =
                crate::trading::button_rects(line, &self.locale.words, plot.right() - 4.0, y);
            p.fill_round_rect(label, TAG_RADIUS, color);
            p.text(
                &line.label,
                Point::new(label.x + 5.0, y),
                TextStyle {
                    color: self.theme.bg,
                    size: crate::trading::LABEL_TEXT,
                    align: Align::Left,
                    baseline: Baseline::Middle,
                },
            );
            for (button, rect) in buttons {
                p.fill_rect(rect, self.theme.bg);
                let r = rect;
                p.stroke_path(
                    &[
                        Point::new(r.x, r.y),
                        Point::new(r.right(), r.y),
                        Point::new(r.right(), r.bottom()),
                        Point::new(r.x, r.bottom()),
                        Point::new(r.x, r.y),
                    ],
                    Stroke::solid(color, 1.0),
                );
                p.text(
                    self.locale.words.text(button.word()),
                    Point::new(r.x + r.width / 2.0, y),
                    TextStyle {
                        color,
                        size: crate::trading::LABEL_TEXT,
                        align: Align::Center,
                        baseline: Baseline::Middle,
                    },
                );
            }
        }
    }

    /// The newest bar as drawn, which a smoothing chart glides between real ticks.
    pub(crate) fn drawn_last(&self) -> Option<crate::bars::Bar> {
        self.drawn_bar(self.bars.len().checked_sub(1)?)
    }

    pub(crate) fn tone(&self, tone: crate::trading::LineTone) -> crate::paint::Rgba {
        use crate::trading::LineTone;
        match tone {
            LineTone::Buy | LineTone::Target => self.theme.up,
            LineTone::Sell | LineTone::Stop => self.theme.down,
            LineTone::Position => self.theme.accent,
            LineTone::Draft => self.theme.muted,
        }
    }
}
