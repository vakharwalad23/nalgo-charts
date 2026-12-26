//! Where everything sits: the price pane, indicator panes and axes, and the scales fitted to the
//! bars on screen.

use super::Chart;
use crate::drawings::DrawingPoint;
use crate::paint::{Point, Rect};
use crate::scale::{Reads, Scale, ScaleMode};
use rust_decimal::prelude::ToPrimitive;

/// Least width of the price axis; long numbers and large text widen it.
pub const PRICE_AXIS_WIDTH: f64 = 64.0;
/// Steps the price axis widens in, so a digit more rarely moves the bars.
const AXIS_STEP_PX: f64 = 4.0;
/// Room beside the text of a price label.
pub(crate) const AXIS_PAD_PX: f64 = 11.0;
/// Share of the last price a unit of change sizes the axis for.
const CHANGE_SHARE: f64 = 0.1;
/// Height of the time axis at the bottom.
pub const TIME_AXIS_HEIGHT: f64 = 22.0;
/// Share of the height each indicator pane takes.
const PANE_SHARE: f64 = 0.2;
/// Most of the height indicator panes take together.
const PANES_MOST: f64 = 0.5;
/// Share of the price pane volume bars rise to.
pub(crate) const VOLUME_SHARE: f64 = 0.2;

/// The rectangles of a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Price pane.
    pub plot: Rect,
    /// Indicator panes by indicator id, top to bottom.
    pub panes: Vec<(String, Rect)>,
    /// Price axis beside every pane.
    pub axis: Rect,
    /// Time axis under the panes.
    pub time_axis: Rect,
}

/// Which part of a frame to draw. A host that keeps the base and the overlay as images redraws
/// only the live part, the top and the pointer on a tick, and draws them in the order base, live,
/// overlay, top, pointer, which stacks every mark as a full frame does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Everything, in one pass.
    #[default]
    Full,
    /// Everything but the pointer: the scene layers in the order a full frame has.
    Body,
    /// What changes only with the view and closed bars: background, grid, bands, closed bars and
    /// their indicator values, levels and axis labels. Its key is `Chart::base_key`.
    Base,
    /// What a tick moves under the drawings: the newest bar with its volume and indicator
    /// segments.
    Live,
    /// The drawings, which sit above every bar; they change only when the base key does.
    Overlay,
    /// What a tick moves above the drawings: the last price line, alert lines, trade lines and
    /// the axis tags.
    Top,
    /// The crosshair with its tags and the legend.
    Pointer,
}

impl Layer {
    /// Whether the layer holds what only a base change moves: closed bars and all under them.
    pub fn base(self) -> bool {
        matches!(self, Self::Full | Self::Body | Self::Base)
    }

    pub(crate) fn live(self) -> bool {
        matches!(self, Self::Full | Self::Body | Self::Live)
    }

    pub(crate) fn overlay(self) -> bool {
        matches!(self, Self::Full | Self::Body | Self::Overlay)
    }

    pub(crate) fn top(self) -> bool {
        matches!(self, Self::Full | Self::Body | Self::Top)
    }

    pub(crate) fn pointer(self) -> bool {
        matches!(self, Self::Full | Self::Pointer)
    }

    // Whether the layer draws bars, indicators or levels, the parts split at the newest bar
    pub(crate) fn bars(self) -> bool {
        self.base() || self.live()
    }
}

/// The layout and the scales of one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Rectangles.
    pub layout: Layout,
    /// Price pane scale.
    pub price: Scale,
    /// One scale per indicator pane, in layout order.
    pub panes: Vec<Scale>,
    /// First and last bar on screen.
    pub visible: Option<(usize, usize)>,
    /// The part being drawn.
    pub layer: Layer,
}

impl Chart {
    /// The rectangles at the current size.
    pub fn layout(&self) -> Layout {
        let axis_width = self.axis_width();
        let w = (self.width - axis_width).max(0.0);
        let left = if self.look.axis.left { axis_width } else { 0.0 };
        let h = (self.height - TIME_AXIS_HEIGHT).max(0.0);
        let ids: Vec<&str> = self
            .indicators
            .iter()
            .filter(|(_, i)| i.visible && !i.overlay())
            .map(|(id, _)| id)
            .collect();
        let share = if ids.is_empty() {
            0.0
        } else {
            (PANE_SHARE * ids.len() as f64).min(PANES_MOST) / ids.len() as f64
        };
        let (plot_h, heights) = super::panes::pane_heights(&ids, &self.pane_shares, share, h);
        let mut y = plot_h;
        let panes = ids
            .iter()
            .zip(heights)
            .map(|(id, pane_h)| {
                let rect = Rect::new(left, y, w, pane_h);
                y += pane_h;
                ((*id).to_owned(), rect)
            })
            .collect();
        Layout {
            plot: Rect::new(left, 0.0, w, plot_h),
            panes,
            axis: Rect::new(if left > 0.0 { 0.0 } else { w }, 0.0, axis_width, h),
            time_axis: Rect::new(left, h, w, TIME_AXIS_HEIGHT),
        }
    }

    // Wide enough for the last price as the axis writes it
    fn axis_width(&self) -> f64 {
        let last = self.bars.last().map_or(0.0, |b| b.close);
        let chars = match &self.look.unit {
            Some(unit) if !self.settings.scale.is_rebased() => {
                let share = if unit.is_change() { CHANGE_SHARE } else { 1.0 };
                let mut text = String::new();
                unit.push_price(
                    &mut text,
                    &self.locale.numbers,
                    last * share,
                    self.decimals(),
                );
                text.chars().count()
            }
            _ => {
                let text = self.locale.numbers.text(last, self.decimals());
                text.chars().count()
            }
        };
        let text = chars as f64 * self.look.text * crate::paint::GLYPH_ADVANCE;
        let steps = ((text + AXIS_PAD_PX) / AXIS_STEP_PX).ceil();
        (steps * AXIS_STEP_PX).max(PRICE_AXIS_WIDTH)
    }

    /// The layout with its scales fitted to the bars on screen, each scale as drawn while a
    /// smoothing chart glides it.
    pub fn frame(&self) -> Frame {
        let mut frame = self.target_frame();
        frame.price = self.shown_scale(frame.price);
        for ((id, _), scale) in frame.layout.panes.iter().zip(&mut frame.panes) {
            *scale = self.glided(self.motion.panes.get(id), *scale);
        }
        if self.manual.is_some() {
            frame.price = frame.price.snapped(self.pixel);
        }
        frame
    }

    /// The layout with its scales fitted to the bars on screen, where every glide heads.
    pub(crate) fn target_frame(&self) -> Frame {
        let layout = self.layout();
        let visible = self.view.visible(self.bars.len(), layout.plot.width);
        let price = self.price_scale(&layout, visible);
        let (closed, live) = self.live_split(visible);
        let panes = layout
            .panes
            .iter()
            .map(|(id, rect)| {
                let ind = self.indicators.get(id);
                let range = |r: Option<(usize, usize)>| {
                    r.zip(ind).and_then(|((a, b), ind)| ind.value_range(a, b))
                };
                let live = live.map(|f| (f, f));
                Scale::fit_live(range(closed), range(live), rect.y, rect.height)
            })
            .collect();
        Frame {
            layout,
            price,
            panes,
            visible,
            layer: Layer::Full,
        }
    }

    fn price_scale(&self, layout: &Layout, visible: Option<(usize, usize)>) -> Scale {
        let mode = self.settings.scale;
        let unit = self.look.unit.as_ref().filter(|_| !mode.is_rebased());
        // Rebased scales and units of change count from the first visible close
        let base = if mode.is_rebased() || unit.is_some_and(crate::units::Unit::is_change) {
            visible
                .and_then(|(from, _)| self.bars.get(from))
                .map_or(0.0, |b| b.close)
        } else {
            0.0
        };
        let dressed = |scale: Scale| {
            self.locked(Scale {
                base,
                reads: unit
                    .and_then(|u| u.reads(base))
                    .unwrap_or(Reads::of_mode(scale.mode, base)),
                inverted: self.look.axis.inverted,
                ..scale
            })
        };
        // A hand-set scale holds only in the mode it was set in
        if let Some(manual) = self.manual.filter(|m| same_mapping(m.mode, mode)) {
            return dressed(Scale {
                y: layout.plot.y,
                height: layout.plot.height.max(1.0),
                mode,
                ..manual
            });
        }
        let (closed, live) = self.live_split(visible);
        let range = |r: Option<(usize, usize)>| {
            let (from, to) = r?;
            let mut range = self.series_range(from, to);
            if self.look.axis.price_only {
                return range;
            }
            // Hidden indicators never stretch the scale
            for ind in self
                .indicators
                .values()
                .filter(|i| i.visible && i.overlay())
            {
                if let Some((lo, hi)) = ind.value_range(from, to) {
                    range = Some(range.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
                }
            }
            if let Some((first, _)) = visible
                && let Some((lo, hi)) = self.compare_range(first, (from, to))
            {
                range = Some(range.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
            }
            range
        };
        let live = live.map(|f| (f, f));
        let (mut closed, mut live) = (range(closed), range(live));
        if let Some((lo, hi)) = self.lines_range(mode) {
            // Lines join the closed range so the forming bar still moves the scale in steps
            let target = if closed.is_some() {
                &mut closed
            } else {
                &mut live
            };
            if let Some((a, b)) = target {
                *target = Some((a.min(lo), b.max(hi)));
            }
        }
        let plot = layout.plot;
        dressed(Scale::fit_live_in(
            mode,
            base,
            closed,
            live,
            plot.y,
            plot.height,
        ))
    }

    /// Lowest and highest trade line price when the scale fits lines; a dragged line counts at
    /// its price before the drag, so the scale never chases the pointer.
    fn lines_range(&self, mode: ScaleMode) -> Option<(f64, f64)> {
        if !self.settings.fit_lines {
            return None;
        }
        self.lines
            .lines()
            .iter()
            .filter_map(|l| l.price.to_f64())
            .filter(|p| p.is_finite() && (mode != ScaleMode::Log || *p > 0.0))
            .fold(None, |r, p| {
                Some(r.map_or((p, p), |(a, b): (f64, f64)| (a.min(p), b.max(p))))
            })
    }

    /// The visible bars split into the closed ones and the forming bar when it is on screen;
    /// scales fit the closed bars and let the forming bar move them only in steps.
    pub fn live_split(
        &self,
        visible: Option<(usize, usize)>,
    ) -> (Option<(usize, usize)>, Option<usize>) {
        let Some((from, to)) = visible else {
            return (None, None);
        };
        let forming = (self.bars.closed() < self.bars.len()).then(|| self.bars.len() - 1);
        match forming {
            Some(f) if to >= f => ((from < f).then(|| (from, f - 1)), Some(f)),
            _ => (Some((from, to)), None),
        }
    }

    /// Pixel x of a time.
    pub(crate) fn x_of_time(&self, frame: &Frame, time: i64) -> f64 {
        self.x_at(frame, self.bars.index_of_time(time))
    }

    /// The drawing point under a pixel: the nearest bar's open time and the price there, snapped
    /// by the magnet.
    pub(crate) fn point_at(&self, frame: &Frame, p: Point) -> Option<DrawingPoint> {
        let index = self.bar_at(frame, p.x);
        Some(DrawingPoint {
            timestamp: self.bars.time_of_index(index)?,
            value: self.snapped_value(frame, index, p.y),
        })
    }
}

// Every scale but a log one maps prices the same way
fn same_mapping(a: ScaleMode, b: ScaleMode) -> bool {
    matches!(a, ScaleMode::Log) == matches!(b, ScaleMode::Log)
}
