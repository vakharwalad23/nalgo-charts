//! The chart as an SVG picture.

use std::fmt::Write;

use nalgo_charts_core::Chart;
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle};

/// Draws a chart at the size of its last `resize` as an SVG document.
///
/// The letters come from a font of the program that shows the picture, and the fill under an area
/// chart has one even shade.
#[must_use]
pub fn to_svg(chart: &Chart) -> String {
    let (width, height) = chart.size();
    let mut svg = Svg(String::new());
    svg.add(format_args!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\" font-family=\"'Anek Latin', system-ui, sans-serif\" \
         style=\"font-variant-numeric: tabular-nums\">\n",
    ));
    chart.render(&mut svg);
    svg.add(format_args!("</svg>\n"));
    svg.0
}

struct Svg(String);

impl Svg {
    fn add(&mut self, part: std::fmt::Arguments<'_>) {
        // Writing to a string does not fail
        let _ = self.0.write_fmt(part);
    }

    fn points(&mut self, points: &[Point]) {
        for Point { x, y } in points {
            self.add(format_args!("{x:.2},{y:.2} "));
        }
    }
}

impl Painter for Svg {
    fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        self.fill_round_rect(rect, 0.0, color);
    }

    fn fill_round_rect(&mut self, rect: Rect, radius: f64, color: Rgba) {
        // A box drawn upwards has a negative size, which SVG refuses
        let (x, y) = (rect.x.min(rect.right()), rect.y.min(rect.bottom()));
        let (width, height) = (rect.width.abs(), rect.height.abs());
        self.add(format_args!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{width:.2}\" height=\"{height:.2}\" \
             rx=\"{radius:.2}\" fill=\"{color}\"/>\n",
        ));
    }

    fn stroke_path(&mut self, points: &[Point], stroke: Stroke) {
        self.add(format_args!("<polyline points=\""));
        self.points(points);
        self.add(format_args!(
            "\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"",
            stroke.color, stroke.width
        ));
        if let [on, off] = stroke.dash.pattern() {
            self.add(format_args!(" stroke-dasharray=\"{on} {off}\""));
        }
        self.add(format_args!("/>\n"));
    }

    fn fill_path(&mut self, points: &[Point], color: Rgba) {
        self.add(format_args!("<polygon points=\""));
        self.points(points);
        self.add(format_args!("\" fill=\"{color}\"/>\n"));
    }

    fn fill_circle(&mut self, center: Point, radius: f64, color: Rgba) {
        let Point { x, y } = center;
        self.add(format_args!(
            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{radius:.2}\" fill=\"{color}\"/>\n"
        ));
    }

    fn text(&mut self, text: &str, at: Point, style: TextStyle) {
        let anchor = match style.align {
            Align::Left => "start",
            Align::Center => "middle",
            Align::Right => "end",
        };
        // Not every SVG reader knows `dominant-baseline`, so the letters are moved by hand
        let drop = match style.baseline {
            Baseline::Top => 0.8,
            Baseline::Middle => 0.35,
            Baseline::Bottom => -0.2,
        };
        self.add(format_args!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{}\" text-anchor=\"{anchor}\" fill=\"{}\">",
            at.x,
            at.y + drop * style.size,
            style.size,
            style.color,
        ));
        for letter in text.chars() {
            match letter {
                '&' => self.0.push_str("&amp;"),
                '<' => self.0.push_str("&lt;"),
                // Control characters may not appear in XML at all
                other if other.is_control() => self.0.push(' '),
                other => self.0.push(other),
            }
        }
        self.add(format_args!("</text>\n"));
    }

    // A picture inside the picture cuts off what leaves it, and needs no id as a clip path does
    fn clip(&mut self, rect: Rect) {
        let (x, y) = (rect.x, rect.y);
        let (width, height) = (rect.width.max(0.0), rect.height.max(0.0));
        self.add(format_args!(
            "<svg x=\"{x:.2}\" y=\"{y:.2}\" width=\"{width:.2}\" height=\"{height:.2}\" \
             viewBox=\"{x:.2} {y:.2} {width:.2} {height:.2}\">\n",
        ));
    }

    fn unclip(&mut self) {
        self.add(format_args!("</svg>\n"));
    }
}
