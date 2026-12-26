//! Where shapes are on screen, and which one is under a pointer.

use nalgo_charts_core::chart::{Chart, Frame, PointerType, line_reach};
use nalgo_charts_core::paint::{Align, Point, Rect, distance_to_segment, text_width};

use crate::Shapes;
use crate::shape::{Across, Anchor, Kind, Shape, Up};

/// Room around the text of a label, in pixels.
const LABEL_PAD_PX: (f64, f64) = (6.0, 3.0);

impl Anchor {
    pub(crate) fn pixel(&self, chart: &Chart, frame: &Frame) -> Point {
        let plot = frame.layout.plot;
        let x = match self.x {
            Across::Time(time) => chart.x_at(frame, chart.bars().index_of_time(time)),
            Across::Share(share) => plot.x + plot.width * share,
        };
        let y = match self.y {
            Up::Price(price) => frame.price.y_of(price),
            Up::Share(share) => plot.y + plot.height * share,
        };
        Point::new(x + self.off.0, y + self.off.1)
    }

    /// The point moved by pixels, a time by whole bars.
    pub(crate) fn moved(&self, chart: &Chart, frame: &Frame, by: Point) -> Self {
        let plot = frame.layout.plot;
        let whole = (by.x / chart.view().bar_space()).round();
        let x = match self.x {
            Across::Time(time) if whole != 0.0 => {
                let index = chart.bars().index_of_time(time) + whole;
                Across::Time(chart.bars().time_at(index).unwrap_or(time))
            }
            Across::Share(share) => Across::Share(share + by.x / plot.width),
            Across::Time(_) => self.x,
        };
        let y = match self.y {
            Up::Price(price) if by.y != 0.0 => {
                Up::Price(frame.price.value_at(frame.price.y_of(price) + by.y))
            }
            Up::Share(share) => Up::Share(share + by.y / plot.height),
            Up::Price(_) => self.y,
        };
        Self {
            x,
            y,
            off: self.off,
        }
    }
}

/// The box around points.
pub(crate) fn bounds(points: &[Point]) -> Rect {
    let low = |v: fn(&Point) -> f64| points.iter().map(v).fold(f64::INFINITY, f64::min);
    let high = |v: fn(&Point) -> f64| points.iter().map(v).fold(f64::NEG_INFINITY, f64::max);
    let (left, top) = (low(|p| p.x), low(|p| p.y));
    Rect::new(left, top, high(|p| p.x) - left, high(|p| p.y) - top)
}

fn near_line(points: &[Point], at: Point, reach: f64) -> bool {
    let near = |w: &[Point]| distance_to_segment(at, w[0], w[1]) <= reach;
    points.windows(2).any(near)
}

fn inside(points: &[Point], at: Point) -> bool {
    let mut odd = false;
    let ends = points.iter().skip(1).chain(points.first());
    for (a, b) in points.iter().zip(ends) {
        let crosses = (a.y > at.y) != (b.y > at.y);
        if crosses && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

impl Shape {
    pub(crate) fn pixels(&self, chart: &Chart, frame: &Frame, out: &mut Vec<Point>) {
        out.clear();
        out.extend(self.points.iter().map(|a| a.pixel(chart, frame)));
    }

    pub(crate) fn text_px(&self, chart: &Chart) -> f64 {
        self.text_size.unwrap_or_else(|| chart.text_px())
    }

    /// The box a shape covers, where its points are on screen.
    pub(crate) fn covers(&self, chart: &Chart, points: &[Point]) -> Rect {
        let first = points.first().copied().unwrap_or(Point::new(0.0, 0.0));
        match self.kind {
            Kind::Line | Kind::Area | Kind::Rect => bounds(points),
            Kind::Circle => {
                let r = self.radius;
                Rect::new(first.x - r, first.y - r, 2.0 * r, 2.0 * r)
            }
            Kind::Label => {
                let size = self.text_px(chart);
                let text = self.text.as_deref().unwrap_or_default();
                let wide = text_width(text, size) + 2.0 * LABEL_PAD_PX.0;
                let tall = size + 2.0 * LABEL_PAD_PX.1;
                let left = match self.align {
                    Align::Left => first.x,
                    Align::Center => first.x - wide / 2.0,
                    Align::Right => first.x - wide,
                };
                Rect::new(left, first.y - tall / 2.0, wide, tall)
            }
        }
    }

    fn holds(&self, chart: &Chart, points: &[Point], at: Point, reach: f64) -> bool {
        match self.kind {
            Kind::Line => near_line(points, at, reach + self.width / 2.0),
            Kind::Area => {
                (self.fill.is_some() && inside(points, at)) || near_line(points, at, reach)
            }
            Kind::Circle => points
                .iter()
                .any(|c| c.distance(at) <= self.radius.max(reach)),
            Kind::Rect | Kind::Label => self.covers(chart, points).contains(at),
        }
    }
}

impl Shapes {
    /// The shape on top at a point: the ones over the bars before those under them.
    pub(crate) fn shape_at(
        &self,
        chart: &Chart,
        frame: &Frame,
        at: Point,
        device: PointerType,
    ) -> Option<&Shape> {
        let mut pixels = self.pixels.borrow_mut();
        let mut found = |below: bool| {
            let mut from_top = self.list.iter().rev();
            from_top.find(|s| {
                if !s.hit || s.below != below {
                    return false;
                }
                s.pixels(chart, frame, &mut pixels);
                s.holds(chart, &pixels, at, line_reach(device))
            })
        };
        found(false).or_else(|| found(true))
    }
}
