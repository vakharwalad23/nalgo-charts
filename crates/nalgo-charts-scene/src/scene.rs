//! A scene: the chart's paint calls as GPU-ready triangles. Every shape and glyph is a vertex
//! with a position in logical pixels, a texel of the glyph atlas and a color; batches cut the
//! index list wherever the clip changes, so a backend draws a scene with one pipeline, one
//! vertex buffer and one draw call per clip.

use bytemuck::{Pod, Zeroable};
use nalgo_charts_core::paint::{
    Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle, rounded,
};

use crate::atlas::{Atlas, WHITE_TEXEL};
use crate::fill::Fill;
use crate::tess;

/// One corner of a triangle: position in logical pixels, atlas texel in atlas pixels, and the
/// color as `r g b a` bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// Left, in logical pixels.
    pub x: f32,
    /// Top, in logical pixels.
    pub y: f32,
    /// Atlas column, in atlas pixels.
    pub u: f32,
    /// Atlas row, in atlas pixels.
    pub v: f32,
    /// Color bytes `r g b a` in memory order.
    pub color: u32,
}

impl Vertex {
    /// A corner of a shape in one color, sampling the atlas where it is solid.
    pub(crate) fn solid(x: f64, y: f64, color: u32) -> Self {
        Self {
            x: x as f32,
            y: y as f32,
            u: WHITE_TEXEL,
            v: WHITE_TEXEL,
            color,
        }
    }
}

/// A clip in device pixels; a backend sets it as the scissor rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DeviceClip {
    /// Left.
    pub x: u32,
    /// Top.
    pub y: u32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// A run of indices drawn under one clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    /// First index.
    pub first: u32,
    /// Index count.
    pub count: u32,
    /// The scissor rectangle.
    pub clip: DeviceClip,
    /// First vertex the batch's indices point at; a batch spans at most `BATCH_VERTICES`
    /// vertices from it, so hosts with 16-bit indices (Flutter) draw it rebased.
    pub base: u32,
}

/// Most vertices one batch spans, the 16-bit index range.
pub const BATCH_VERTICES: usize = 65_536;

/// The triangles of one layer of a chart frame.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// Vertices.
    pub vertices: Vec<Vertex>,
    /// Triangle corners, three per triangle.
    pub indices: Vec<u32>,
    /// Index runs by clip, in paint order.
    pub batches: Vec<Batch>,
    width: f64,
    height: f64,
    scale: f64,
    clips: Vec<Rect>,
    // The clips together, kept so a shape need not intersect them again
    clip: Option<DeviceClip>,
    sealed: bool,
    fill: Fill,
}

pub(crate) const fn color_word(c: Rgba) -> u32 {
    u32::from_le_bytes([c.r, c.g, c.b, c.a])
}

impl Scene {
    /// Empties the scene for a frame of `width` by `height` logical pixels at `scale` device
    /// pixels per logical pixel, keeping its capacity.
    pub fn begin(&mut self, width: f64, height: f64, scale: f64) {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
        self.clips.clear();
        self.sealed = false;
        self.width = width.max(0.0);
        self.height = height.max(0.0);
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self.reclip();
    }

    /// Device pixels per logical pixel.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Size of the target in device pixels.
    pub fn device_size(&self) -> (u32, u32) {
        (
            device(self.width * self.scale),
            device(self.height * self.scale),
        )
    }

    /// A painter that adds to this scene, rasterising glyphs into `atlas`.
    pub fn painter<'a>(&'a mut self, atlas: &'a mut Atlas) -> ScenePainter<'a> {
        ScenePainter { scene: self, atlas }
    }

    fn reclip(&mut self) {
        let full = Rect::new(0.0, 0.0, self.width, self.height);
        let r = self.clips.iter().fold(full, |acc, c| intersect(acc, *c));
        let s = self.scale;
        let (x0, y0) = (device((r.x * s).floor()), device((r.y * s).floor()));
        let x1 = device(((r.x + r.width) * s).ceil());
        let y1 = device(((r.y + r.height) * s).ceil());
        let (w, h) = self.device_size();
        let (x1, y1) = (x1.min(w), y1.min(h));
        self.clip = (x1 > x0 && y1 > y0).then(|| DeviceClip {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        });
    }

    /// Ends the current batch, so what follows starts a new one, and returns the batch count:
    /// a host draws the batches before and after the mark apart, with another layer between.
    pub fn seal(&mut self) -> usize {
        self.sealed = true;
        self.batches.len()
    }

    // Opens the batch `adding` new vertices go into; false when the clip leaves nothing to draw
    fn open(&mut self, adding: usize) -> bool {
        let Some(clip) = self.clip else {
            return false;
        };
        let end = index_word(self.indices.len());
        let next = self.vertices.len();
        let sealed = std::mem::take(&mut self.sealed);
        match self.batches.last_mut() {
            Some(b)
                if !sealed
                    && b.clip == clip
                    && b.first + b.count == end
                    && next + adding - b.base as usize <= BATCH_VERTICES => {}
            _ => self.batches.push(Batch {
                first: end,
                count: 0,
                clip,
                base: index_word(next),
            }),
        }
        true
    }

    fn close(&mut self) {
        let end = index_word(self.indices.len());
        if let Some(b) = self.batches.last_mut() {
            b.count = end - b.first;
        }
    }

    /// Adds triangles: `vertices` and indices counted from the first of them.
    pub(crate) fn push(&mut self, vertices: &[Vertex], indices: &[u32]) {
        if vertices.is_empty() || indices.is_empty() || !self.open(vertices.len()) {
            return;
        }
        let base = index_word(self.vertices.len());
        self.vertices.extend_from_slice(vertices);
        self.indices.extend(indices.iter().map(|i| base + i));
        self.close();
    }

    /// Adds up to `most` quads of one color, checking the clip and the batch once for the lot.
    pub(crate) fn quads(
        &mut self,
        quads: impl Iterator<Item = [(f64, f64); 4]>,
        most: usize,
        color: u32,
    ) {
        // More than a batch holds goes in one by one, each finding its own batch
        if most * 4 > BATCH_VERTICES {
            return quads.for_each(|q| self.quad(q, color));
        }
        if most == 0 || !self.open(most * 4) {
            return;
        }
        self.vertices.reserve(most * 4);
        self.indices.reserve(most * 6);
        for corners in quads {
            let i = index_word(self.vertices.len());
            self.vertices
                .extend(corners.map(|(x, y)| Vertex::solid(x, y, color)));
            self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        self.close();
        // Nothing had length: the empty batch goes, and the next one must not join the one before
        if self.batches.pop_if(|b| b.count == 0).is_some() {
            self.sealed = true;
        }
    }

    /// Adds a quad of one color with its corners in order around it.
    pub(crate) fn quad(&mut self, corners: [(f64, f64); 4], color: u32) {
        let v = corners.map(|(x, y)| Vertex::solid(x, y, color));
        self.push(&v, &[0, 1, 2, 0, 2, 3]);
    }
}

fn device(v: f64) -> u32 {
    if v.is_finite() && v > 0.0 {
        v.min(f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

fn index_word(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn intersect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

// Triangles from the first of the sixteen outline points to every edge that does not touch it
const ROUND_FAN: [u32; 42] = {
    let mut out = [0; 42];
    let mut k = 0;
    while k < 14 {
        out[k as usize * 3 + 1] = k + 1;
        out[k as usize * 3 + 2] = k + 2;
        k += 1;
    }
    out
};

/// Adds paint calls to a scene.
pub struct ScenePainter<'a> {
    scene: &'a mut Scene,
    atlas: &'a mut Atlas,
}

impl Painter for ScenePainter<'_> {
    fn fill_rect(&mut self, r: Rect, color: Rgba) {
        if color.a == 0 || r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let (x1, y1) = (r.x + r.width, r.y + r.height);
        self.scene.quad(
            [(r.x, r.y), (x1, r.y), (x1, y1), (r.x, y1)],
            color_word(color),
        );
    }

    fn fill_rect_soft(&mut self, r: Rect, color: Rgba) {
        if color.a == 0 || r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let s = self.scene.scale;
        let (top, bottom) = (r.y * s, (r.y + r.height) * s);
        let (first, last) = (top.floor(), bottom.floor());
        // Triangles cover whole device pixels with no antialiasing on Flutter's vertex path, so
        // each cut row is its own quad with the color's alpha scaled by the share covered
        let rows = if first == last {
            [
                (first, first + 1.0, bottom - top),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
            ]
        } else {
            [
                (first, first + 1.0, first + 1.0 - top),
                (first + 1.0, last, 1.0),
                (last, last + 1.0, bottom - last),
            ]
        };
        let alpha = f64::from(color.a) / 255.0;
        for (y0, y1, cover) in rows {
            if y1 <= y0 || cover <= 0.0 {
                continue;
            }
            let c = color.with_alpha(alpha * cover.min(1.0));
            let (y0, y1, x1) = (y0 / s, y1 / s, r.x + r.width);
            self.scene
                .quad([(r.x, y0), (x1, y0), (x1, y1), (r.x, y1)], color_word(c));
        }
    }

    fn fill_round_rect(&mut self, r: Rect, radius: f64, color: Rgba) {
        if color.a == 0 || r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let word = color_word(color);
        let corners = rounded(r, radius).map(|p| Vertex::solid(p.x, p.y, word));
        self.scene.push(&corners, &ROUND_FAN);
    }

    fn fill_fade(&mut self, points: &[Point], full: f64, floor: f64, color: Rgba) {
        let tall = floor - full;
        if color.a == 0 || points.len() < 2 || tall == 0.0 {
            return;
        }
        // The alpha falls evenly with the height, so a triangle between corners shades it exactly
        let shade = |y: f64| {
            let share = ((floor - y) / tall).clamp(0.0, 1.0);
            color_word(color.with_alpha(f64::from(color.a) / 255.0 * share))
        };
        let clear = color_word(color.with_alpha(0.0));
        for pair in points.windows(2) {
            let &[a, b] = pair else { continue };
            if a.x == b.x {
                continue;
            }
            let corners = [
                Vertex::solid(a.x, a.y, shade(a.y)),
                Vertex::solid(b.x, b.y, shade(b.y)),
                Vertex::solid(b.x, floor, clear),
                Vertex::solid(a.x, floor, clear),
            ];
            self.scene.push(&corners, &[0, 1, 2, 0, 2, 3]);
        }
    }

    fn stroke_path(&mut self, points: &[Point], stroke: Stroke) {
        if stroke.color.a == 0 || points.len() < 2 {
            return;
        }
        tess::stroke(self.scene, points, stroke);
    }

    fn fill_path(&mut self, points: &[Point], color: Rgba) {
        if color.a == 0 || points.len() < 3 {
            return;
        }
        // Taken out while it adds to the scene that holds it
        let mut fill = std::mem::take(&mut self.scene.fill);
        fill.add(self.scene, points, color_word(color));
        self.scene.fill = fill;
    }

    fn fill_circle(&mut self, center: Point, radius: f64, color: Rgba) {
        if color.a == 0 || radius <= 0.0 {
            return;
        }
        tess::circle(self.scene, center, radius, color_word(color));
    }

    fn text(&mut self, text: &str, at: Point, style: TextStyle) {
        if style.color.a == 0 || text.is_empty() {
            return;
        }
        let scale = self.scene.scale;
        let run = self.atlas.layout(text, style.size, scale);
        let x = match style.align {
            Align::Left => at.x,
            Align::Center => at.x - run.width / 2.0,
            Align::Right => at.x - run.width,
        };
        let top = match style.baseline {
            Baseline::Top => at.y,
            Baseline::Middle => at.y - run.height / 2.0,
            Baseline::Bottom => at.y - run.height,
        };
        // Glyph quads sit on whole device pixels so text stays as crisp as the atlas
        let snap = |v: f64| (v * scale).round() / scale;
        let (x, baseline) = (snap(x), snap(top + run.ascent));
        let color = color_word(style.color);
        for g in &run.glyphs {
            let (gx, gy) = (x + g.x, baseline + g.y);
            let (gw, gh) = (g.width, g.height);
            let quad = [
                (gx, gy, g.u, g.v),
                (gx + gw, gy, g.u + g.texels.0, g.v),
                (gx + gw, gy + gh, g.u + g.texels.0, g.v + g.texels.1),
                (gx, gy + gh, g.u, g.v + g.texels.1),
            ]
            .map(|(x, y, u, v)| Vertex {
                x: x as f32,
                y: y as f32,
                u: u as f32,
                v: v as f32,
                color,
            });
            self.scene.push(&quad, &[0, 1, 2, 0, 2, 3]);
        }
    }

    fn clip(&mut self, rect: Rect) {
        self.scene.clips.push(rect);
        self.scene.reclip();
    }

    fn unclip(&mut self) {
        self.scene.clips.pop();
        self.scene.reclip();
    }
}
