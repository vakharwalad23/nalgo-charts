//! Paint calls encoded as 32-bit words: an opcode, then its fields, floats as `f32` bits and
//! colors as `0xrrggbbaa`. Text bytes go to a side buffer the text ops point into. In mesh mode
//! rectangles and thin solid lines become triangles in a vertex buffer instead (`crate::mesh`).

use nalgo_charts_core::paint::{
    Align, Baseline, Dash, Painter, Point, Rect, Rgba, Stroke, TextStyle, rounded,
};

/// Opcodes of the frame buffer; the Dart painter mirrors these numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Op {
    /// `x y w h color`.
    Rect = 0,
    /// `color width dash n` then `n` points as `x y`.
    Stroke = 1,
    /// `color n` then `n` points.
    Fill = 2,
    /// `x y radius color`.
    Circle = 3,
    /// `x y color size align baseline offset length`; the bytes sit in the text buffer.
    Text = 4,
    /// `x y w h`.
    Clip = 5,
    /// No fields.
    Unclip = 6,
    /// `first count index_first index_count`: draw the triangles that `index_count` indices from
    /// `index_first` name, counted from vertex `first` of a run of `count` vertices.
    Vertices = 7,
}

/// One frame of encoded paint calls.
#[derive(Clone, Debug, Default)]
pub struct FrameBuffer {
    /// Opcode and field words.
    pub words: Vec<u32>,
    /// UTF-8 bytes of every text op.
    pub text: Vec<u8>,
    /// Triangle vertices as `x y` pairs, filled only in mesh mode.
    pub vertices: Vec<f32>,
    /// One `0xaarrggbb` color per vertex, the layout of Flutter's `Vertices.raw` colors.
    pub colors: Vec<u32>,
    /// Triangle corners as vertex numbers counted from the first vertex of their run.
    pub indices: Vec<u16>,
    pub(crate) mesh: bool,
    // First vertex and first index not yet covered by a vertices op
    pub(crate) run: usize,
    pub(crate) run_index: usize,
}

/// Where a buffer ended, so a host can cut it back and draw a different tail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    words: usize,
    text: usize,
    vertices: usize,
    indices: usize,
}

pub(crate) const fn color(c: Rgba) -> u32 {
    u32::from_be_bytes([c.r, c.g, c.b, c.a])
}

pub(crate) fn float(v: f64) -> u32 {
    // The painter draws in f32; anything wider is lost on the GPU anyway
    (v as f32).to_bits()
}

const fn dash(d: Dash) -> u32 {
    match d {
        Dash::Solid => 0,
        Dash::Dashed => 1,
        Dash::Dotted => 2,
    }
}

const fn align(a: Align) -> u32 {
    match a {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

const fn baseline(b: Baseline) -> u32 {
    match b {
        Baseline::Top => 0,
        Baseline::Middle => 1,
        Baseline::Bottom => 2,
    }
}

pub(crate) fn len_word(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Mark {
    /// The word count at the mark.
    pub const fn words(&self) -> usize {
        self.words
    }
}

impl FrameBuffer {
    /// Empties the buffers, keeping their capacity for the next frame.
    pub fn clear(&mut self) {
        self.words.clear();
        self.text.clear();
        self.vertices.clear();
        self.colors.clear();
        self.indices.clear();
        self.run = 0;
        self.run_index = 0;
    }

    /// Ends the frame: the last run of triangles gets its vertices op.
    pub fn finish(&mut self) {
        self.flush_run();
    }

    /// The end of the frame so far, after `finish`.
    pub fn mark(&mut self) -> Mark {
        self.flush_run();
        Mark {
            words: self.words.len(),
            text: self.text.len(),
            vertices: self.colors.len(),
            indices: self.indices.len(),
        }
    }

    /// Cuts the buffer back to `mark`.
    pub fn truncate(&mut self, mark: Mark) {
        self.words.truncate(mark.words);
        self.text.truncate(mark.text);
        self.vertices.truncate(mark.vertices * 2);
        self.colors.truncate(mark.vertices);
        self.indices.truncate(mark.indices);
        self.run = self.colors.len();
        self.run_index = self.indices.len();
    }

    fn points(&mut self, points: &[Point]) {
        self.words.push(len_word(points.len()));
        for p in points {
            self.words.push(float(p.x));
            self.words.push(float(p.y));
        }
    }
}

impl Painter for FrameBuffer {
    fn fill_rect(&mut self, rect: Rect, c: Rgba) {
        if self.mesh {
            self.mesh_rect(rect, c);
            return;
        }
        self.words.extend([
            Op::Rect as u32,
            float(rect.x),
            float(rect.y),
            float(rect.width),
            float(rect.height),
            color(c),
        ]);
    }

    fn fill_round_rect(&mut self, rect: Rect, radius: f64, c: Rgba) {
        self.fill_path(&rounded(rect, radius), c);
    }

    fn stroke_path(&mut self, points: &[Point], stroke: Stroke) {
        if self.mesh && self.mesh_stroke(points, stroke) {
            return;
        }
        self.flush_run();
        self.words.extend([
            Op::Stroke as u32,
            color(stroke.color),
            float(stroke.width),
            dash(stroke.dash),
        ]);
        self.points(points);
    }

    fn fill_path(&mut self, points: &[Point], c: Rgba) {
        self.flush_run();
        self.words.extend([Op::Fill as u32, color(c)]);
        self.points(points);
    }

    fn fill_circle(&mut self, center: Point, radius: f64, c: Rgba) {
        self.flush_run();
        self.words.extend([
            Op::Circle as u32,
            float(center.x),
            float(center.y),
            float(radius),
            color(c),
        ]);
    }

    fn text(&mut self, text: &str, at: Point, style: TextStyle) {
        self.flush_run();
        let offset = len_word(self.text.len());
        self.text.extend_from_slice(text.as_bytes());
        self.words.extend([
            Op::Text as u32,
            float(at.x),
            float(at.y),
            color(style.color),
            float(style.size),
            align(style.align),
            baseline(style.baseline),
            offset,
            len_word(text.len()),
        ]);
    }

    fn clip(&mut self, rect: Rect) {
        self.flush_run();
        self.words.extend([
            Op::Clip as u32,
            float(rect.x),
            float(rect.y),
            float(rect.width),
            float(rect.height),
        ]);
    }

    fn unclip(&mut self) {
        self.flush_run();
        self.words.push(Op::Unclip as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_op_has_its_documented_layout() {
        let mut b = FrameBuffer::default();
        let red = Rgba::rgb(255, 0, 0);
        b.fill_rect(Rect::new(1.0, 2.0, 3.0, 4.0), red);
        b.stroke_path(
            &[Point::new(0.0, 0.0), Point::new(5.0, 5.0)],
            Stroke::dashed(red, 1.5),
        );
        b.fill_path(&[Point::new(1.0, 1.0)], red);
        b.fill_circle(Point::new(7.0, 8.0), 2.0, red.with_alpha(0.5));
        let style = TextStyle {
            color: red,
            size: 11.0,
            align: Align::Right,
            baseline: Baseline::Bottom,
        };
        b.text("24,500", Point::new(9.0, 10.0), style);
        b.text("x", Point::new(0.0, 0.0), style);
        b.clip(Rect::new(0.0, 0.0, 10.0, 10.0));
        b.unclip();

        let f = |v: f32| v.to_bits();
        assert_eq!(
            &b.words[..6],
            &[0, f(1.0), f(2.0), f(3.0), f(4.0), 0xff00_00ff]
        );
        assert_eq!(
            &b.words[6..15],
            &[1, 0xff00_00ff, f(1.5), 1, 2, f(0.0), f(0.0), f(5.0), f(5.0)]
        );
        assert_eq!(&b.words[15..19], &[2, 0xff00_00ff, 1, f(1.0)]);
        assert_eq!(b.words[23], f(2.0));
        assert_eq!(b.words[24], 0xff00_0080);
        assert_eq!(
            &b.words[25..34],
            &[4, f(9.0), f(10.0), 0xff00_00ff, f(11.0), 2, 2, 0, 6]
        );
        assert_eq!(b.words[34 + 7], 6);
        assert_eq!(&b.text, b"24,500x");
        assert_eq!(b.words[b.words.len() - 1], Op::Unclip as u32);
        b.clear();
        assert!(b.words.is_empty() && b.text.is_empty());
    }
}
