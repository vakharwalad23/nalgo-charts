//! Mesh mode of the frame buffer: rectangles and thin solid lines become indexed quads (four
//! vertices, six 16-bit indices) in one vertex buffer, so a host draws each run of them with a
//! single `drawVertices` or GPU draw call and replays only the remaining ops (wide or dashed
//! lines, fills, circles, text, clips).

use nalgo_charts_core::paint::{Dash, Point, Rect, Rgba, Stroke};

use crate::encoder::{FrameBuffer, Op, len_word};

/// Widest solid stroke drawn as quads; a wider one needs joins, so it stays a stroke op.
pub const MESH_STROKE_MAX: f64 = 1.5;
/// Most vertices in one run, so every index fits in 16 bits.
pub const RUN_VERTICES: usize = 1 << 16;

const fn argb(c: Rgba) -> u32 {
    u32::from_be_bytes([c.a, c.r, c.g, c.b])
}

impl FrameBuffer {
    /// Turns mesh mode on or off; the next frame uses it.
    pub fn set_mesh(&mut self, on: bool) {
        self.mesh = on;
    }

    /// Whether rectangles and thin lines go to the vertex buffer.
    pub fn mesh(&self) -> bool {
        self.mesh
    }

    /// Vertices in the vertex buffer.
    pub fn vertex_count(&self) -> usize {
        self.colors.len()
    }

    /// Indices in the index buffer.
    pub fn index_count(&self) -> usize {
        self.indices.len()
    }

    pub(crate) fn flush_run(&mut self) {
        let (end, index_end) = (self.colors.len(), self.indices.len());
        if end > self.run {
            self.words.extend([
                Op::Vertices as u32,
                len_word(self.run),
                len_word(end - self.run),
                len_word(self.run_index),
                len_word(index_end - self.run_index),
            ]);
            self.run = end;
            self.run_index = index_end;
        }
    }

    fn quad(&mut self, q: [f64; 8], color: u32) {
        if self.colors.len() - self.run + 4 > RUN_VERTICES {
            self.flush_run();
        }
        // The run holds fewer than RUN_VERTICES vertices, so the first corner fits in 16 bits
        let first = u16::try_from(self.colors.len() - self.run).unwrap_or(u16::MAX - 3);
        self.vertices.extend(q.map(|v| v as f32));
        self.colors.extend_from_slice(&[color; 4]);
        self.indices
            .extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    pub(crate) fn mesh_rect(&mut self, r: Rect, c: Rgba) {
        let (x, y, right, bottom) = (r.x, r.y, r.x + r.width, r.y + r.height);
        self.quad([x, y, right, y, right, bottom, x, bottom], argb(c));
    }

    /// Adds a thin solid stroke as quads, one per segment; false when it must stay a stroke op.
    pub(crate) fn mesh_stroke(&mut self, points: &[Point], stroke: Stroke) -> bool {
        if !matches!(stroke.dash, Dash::Solid) || stroke.width > MESH_STROKE_MAX {
            return false;
        }
        let color = argb(stroke.color);
        let half = stroke.width / 2.0;
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let length = (dx * dx + dy * dy).sqrt();
            if length == 0.0 || !length.is_finite() {
                continue;
            }
            let (nx, ny) = (-dy * half / length, dx * half / length);
            self.quad(
                [
                    a.x + nx,
                    a.y + ny,
                    b.x + nx,
                    b.y + ny,
                    b.x - nx,
                    b.y - ny,
                    a.x - nx,
                    a.y - ny,
                ],
                color,
            );
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use nalgo_charts_core::paint::{Align, Baseline, Painter, TextStyle};

    use super::*;

    #[test]
    fn rects_and_thin_lines_become_one_run_of_triangles() {
        let mut b = FrameBuffer::default();
        b.set_mesh(true);
        let red = Rgba::rgb(255, 0, 0);
        b.fill_rect(Rect::new(1.0, 2.0, 3.0, 4.0), red);
        b.stroke_path(
            &[
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
            ],
            Stroke::solid(red.with_alpha(0.5), 1.0),
        );
        b.finish();
        assert_eq!(b.words, vec![Op::Vertices as u32, 0, 12, 0, 18]);
        assert_eq!(b.vertex_count(), 12);
        assert_eq!(b.index_count(), 18);
        assert_eq!(&b.vertices[..8], &[1.0, 2.0, 4.0, 2.0, 4.0, 6.0, 1.0, 6.0]);
        assert_eq!(&b.indices[..6], &[0, 1, 2, 0, 2, 3]);
        assert_eq!(&b.indices[6..12], &[4, 5, 6, 4, 6, 7]);
        assert_eq!(b.colors[0], 0xffff_0000);
        assert_eq!(b.colors[4], 0x80ff_0000);
        // The horizontal segment is a 1 px band around y = 0
        assert_eq!(&b.vertices[8..12], &[0.0, 0.5, 10.0, 0.5]);
    }

    #[test]
    fn other_ops_split_the_runs_in_paint_order() {
        let mut b = FrameBuffer::default();
        b.set_mesh(true);
        let c = Rgba::rgb(1, 2, 3);
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        b.stroke_path(
            &[Point::new(0.0, 0.0), Point::new(5.0, 5.0)],
            Stroke::dashed(c, 1.0),
        );
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        b.stroke_path(
            &[Point::new(0.0, 0.0), Point::new(5.0, 5.0)],
            Stroke::solid(c, 2.0),
        );
        b.text("a", Point::new(0.0, 0.0), style(c));
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        b.finish();
        let ops: Vec<u32> = op_codes(&b.words);
        assert_eq!(ops, vec![7, 1, 7, 1, 4, 7]);
        assert_eq!(&b.words[..5], &[7, 0, 4, 0, 6]);
        // Every run counts its indices from its own first vertex
        assert_eq!(&b.indices[6..12], &[0, 1, 2, 0, 2, 3]);
        assert_eq!(b.vertex_count(), 12);
    }

    #[test]
    fn a_run_splits_before_its_indices_leave_16_bits() {
        let mut b = FrameBuffer::default();
        b.set_mesh(true);
        let quads = RUN_VERTICES / 4 + 1;
        for k in 0..quads {
            b.fill_rect(Rect::new(k as f64, 0.0, 1.0, 1.0), Rgba::rgb(1, 2, 3));
        }
        b.finish();
        assert_eq!(
            b.words,
            vec![7, 0, 65_536, 0, 98_304, 7, 65_536, 4, 98_304, 6]
        );
        assert_eq!(b.indices[98_304..], [0, 1, 2, 0, 2, 3]);
        assert_eq!(b.indices[98_303], u16::MAX);
    }

    #[test]
    fn a_mark_cuts_words_text_and_vertices_back() {
        let mut b = FrameBuffer::default();
        b.set_mesh(true);
        let c = Rgba::rgb(1, 2, 3);
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        let mark = b.mark();
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        b.text("tail", Point::new(0.0, 0.0), style(c));
        b.finish();
        b.truncate(mark);
        assert_eq!(b.words, vec![7, 0, 4, 0, 6]);
        assert!(b.text.is_empty());
        assert_eq!((b.vertex_count(), b.index_count()), (4, 6));
        b.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), c);
        b.finish();
        assert_eq!(b.words, vec![7, 0, 4, 0, 6, 7, 4, 4, 6, 6]);
    }

    fn style(color: Rgba) -> TextStyle {
        TextStyle {
            color,
            size: 11.0,
            align: Align::Left,
            baseline: Baseline::Top,
        }
    }

    fn op_codes(words: &[u32]) -> Vec<u32> {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(&op) = words.get(i) {
            out.push(op);
            i += match op {
                0 => 6,
                1 => 5 + 2 * words[i + 4] as usize,
                2 => 3 + 2 * words[i + 2] as usize,
                3 | 5 => 5,
                4 => 9,
                6 => 1,
                _ => 5,
            };
        }
        out
    }
}
