//! The glyph atlas: one coverage texture holding every glyph the chart has written at the sizes
//! it wrote them, rasterised at device resolution so text is as sharp as the platform's own.

use ab_glyph_rasterizer::{Point, Rasterizer, point};

use crate::face::{Face, GlyphId, Segment};

/// Anek Latin set narrow, the app's figures face, subset to printable ASCII and currency signs. Its
/// digits are all one width, because characters map straight to glyphs with no font features.
const FONT: &[u8] = include_bytes!("../fonts/AnekChart-Regular.ttf");
/// Side of the square atlas texture in texels.
pub const ATLAS_SIZE: u32 = 1024;
/// Center of the solid block in the atlas corner that shapes sample for full coverage.
pub const WHITE_TEXEL: f32 = 1.0;
/// Side of the solid block.
const WHITE_SIDE: u32 = 2;
/// Empty texels around each glyph so neighbours never bleed into each other.
const PAD: u32 = 1;
/// Share of the atlas rows in use above which `trim` starts it afresh.
const TRIM_SHARE: f64 = 0.75;

/// Where a glyph sits in a laid out run and in the atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    /// Left of the glyph box from the run's start, in logical pixels.
    pub x: f64,
    /// Top of the glyph box from the baseline, in logical pixels.
    pub y: f64,
    /// Width in logical pixels.
    pub width: f64,
    /// Height in logical pixels.
    pub height: f64,
    /// Left texel in the atlas.
    pub u: f64,
    /// Top texel in the atlas.
    pub v: f64,
    /// Width and height in texels.
    pub texels: (f64, f64),
}

/// A line of text laid out against the atlas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// Advance width in logical pixels.
    pub width: f64,
    /// Line height in logical pixels, as a paragraph of the face measures it.
    pub height: f64,
    /// From the top of the line to the baseline, in logical pixels.
    pub ascent: f64,
    /// Glyphs with ink; spaces take an advance and no quad.
    pub glyphs: Vec<PlacedGlyph>,
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    u: u32,
    v: u32,
    w: u32,
    h: u32,
    left: i32,
    top: i32,
}

/// The glyphs of one size, by glyph index; the outer option is empty until the glyph is met, the
/// inner one when it has no ink or no room.
struct GlyphSize {
    key: u32,
    slots: Vec<Option<Option<Slot>>>,
}

/// The dirty part of the atlas a backend uploads before drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dirty {
    /// First row.
    pub y: u32,
    /// Row count.
    pub height: u32,
}

/// Glyph coverage texture with a shelf packer.
pub struct Atlas {
    face: Face,
    texels: Vec<u8>,
    // A chart writes a handful of sizes, so a search in order beats hashing
    sizes: Vec<GlyphSize>,
    shelf_x: u32,
    shelf_y: u32,
    shelf_h: u32,
    dirty: Option<(u32, u32)>,
    generation: u64,
}

impl std::fmt::Debug for Atlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Atlas")
            .field("sizes", &self.sizes.len())
            .field("generation", &self.generation)
            .finish()
    }
}

/// The atlas could not read its embedded face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontError;

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the embedded chart font is invalid")
    }
}

impl std::error::Error for FontError {}

// Size keys are quarter device pixels, so a size never rasterises twice for float noise
fn size_key(px: f64) -> u32 {
    (px * 4.0).round().clamp(4.0, 4096.0) as u32
}

// The chart sizes text by the em, as Flutter's fontSize does, so a size key is pixels per em
fn ppem(key: u32) -> f32 {
    key as f32 / 4.0
}

impl Atlas {
    /// An empty atlas over the embedded face.
    pub fn new() -> Result<Self, FontError> {
        let face = Face::new(FONT).map_err(|_| FontError)?;
        let mut atlas = Self {
            face,
            texels: vec![0; (ATLAS_SIZE * ATLAS_SIZE) as usize],
            sizes: Vec::new(),
            shelf_x: 0,
            shelf_y: 0,
            shelf_h: 0,
            dirty: None,
            generation: 0,
        };
        atlas.reset();
        Ok(atlas)
    }

    fn reset(&mut self) {
        self.texels.fill(0);
        for y in 0..WHITE_SIDE {
            for x in 0..WHITE_SIDE {
                self.texels[(y * ATLAS_SIZE + x) as usize] = 255;
            }
        }
        self.sizes.clear();
        self.shelf_x = WHITE_SIDE + PAD;
        self.shelf_y = 0;
        self.shelf_h = WHITE_SIDE;
        self.dirty = Some((0, ATLAS_SIZE));
        self.generation += 1;
    }

    /// Starts the atlas afresh when most of it is in use; call between frames only, since
    /// scenes built before point into the old layout.
    pub fn trim(&mut self) {
        if f64::from(self.shelf_y + self.shelf_h) > f64::from(ATLAS_SIZE) * TRIM_SHARE {
            self.reset();
        }
    }

    /// Rows from the top that hold glyphs or the solid block.
    pub fn used_rows(&self) -> u32 {
        (self.shelf_y + self.shelf_h).min(ATLAS_SIZE)
    }

    /// Texels, one coverage byte each, row by row.
    pub fn texels(&self) -> &[u8] {
        &self.texels
    }

    /// Bumped whenever the atlas starts afresh.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Rows written since the last call, for the backend to upload.
    pub fn take_dirty(&mut self) -> Option<Dirty> {
        self.dirty.take().map(|(a, b)| Dirty {
            y: a,
            height: b - a,
        })
    }

    fn mark(&mut self, y0: u32, y1: u32) {
        self.dirty = Some(match self.dirty {
            Some((a, b)) => (a.min(y0), b.max(y1)),
            None => (y0, y1),
        });
    }

    // Where the glyphs of a size are kept, added when the size is new
    fn size(&mut self, key: u32) -> usize {
        if let Some(at) = self.sizes.iter().position(|s| s.key == key) {
            return at;
        }
        self.sizes.push(GlyphSize {
            key,
            slots: vec![None; self.face.glyphs()],
        });
        self.sizes.len() - 1
    }

    fn slot(&mut self, size: usize, key: u32, glyph: GlyphId) -> Option<Slot> {
        let at = usize::from(glyph.0);
        if let Some(met) = *self.sizes.get(size)?.slots.get(at)? {
            return met;
        }
        let made = self.rasterise(glyph, key);
        self.sizes[size].slots[at] = Some(made);
        made
    }

    fn rasterise(&mut self, glyph: GlyphId, key: u32) -> Option<Slot> {
        let outline = self.face.outline(glyph, ppem(key))?;
        let (x0, y0, x1, y1) = outline.bounds()?;
        let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
        if w == 0 || h == 0 || w + PAD > ATLAS_SIZE {
            return None;
        }
        if self.shelf_x + w + PAD > ATLAS_SIZE {
            self.shelf_y += self.shelf_h + PAD;
            self.shelf_x = 0;
            self.shelf_h = 0;
        }
        // A full atlas drops the glyph for this frame; the next trim makes room
        if self.shelf_y + h > ATLAS_SIZE {
            return None;
        }
        let mut raster = Rasterizer::new(w as usize, h as usize);
        let at = |p: Point| point(p.x - x0, p.y - y0);
        for segment in &outline.segments {
            match *segment {
                Segment::Line(a, b) => raster.draw_line(at(a), at(b)),
                Segment::Quad(a, b, c) => raster.draw_quad(at(a), at(b), at(c)),
            }
        }
        let (u, v) = (self.shelf_x, self.shelf_y);
        let texels = &mut self.texels;
        raster.for_each_pixel_2d(|x, y, cov| {
            let i = ((v + y) * ATLAS_SIZE + u + x) as usize;
            if let Some(t) = texels.get_mut(i) {
                *t = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        });
        self.shelf_x += w + PAD;
        self.shelf_h = self.shelf_h.max(h);
        self.mark(v, v + h);
        Some(Slot {
            u,
            v,
            w,
            h,
            left: x0 as i32,
            top: y0 as i32,
        })
    }

    /// Lays out `text` at `size` logical pixels for a target of `scale` device pixels per
    /// logical pixel, rasterising glyphs it has not met at that size.
    pub fn layout(&mut self, text: &str, size: f64, scale: f64) -> Run {
        let device = size * scale;
        let key = size_key(device);
        let em = ppem(key);
        let line = self.face.line(em);
        let (ascent, descent, gap) = (
            f64::from(line.ascent),
            f64::from(line.descent),
            f64::from(line.gap),
        );
        let mut run = Run {
            width: 0.0,
            height: (ascent - descent + gap) / scale,
            ascent: (ascent + gap / 2.0) / scale,
            glyphs: Vec::with_capacity(text.len()),
        };
        // The pen moves on whole device pixels so every glyph lands on the texel grid
        let mut pen = 0.0_f64;
        let size = self.size(key);
        for c in text.chars() {
            let glyph = self.face.glyph_id(c);
            if let Some(s) = self.slot(size, key, glyph) {
                run.glyphs.push(PlacedGlyph {
                    x: (pen.round() + f64::from(s.left)) / scale,
                    y: f64::from(s.top) / scale,
                    width: f64::from(s.w) / scale,
                    height: f64::from(s.h) / scale,
                    u: f64::from(s.u),
                    v: f64::from(s.v),
                    texels: (f64::from(s.w), f64::from(s.h)),
                });
            }
            pen += f64::from(self.face.advance(glyph, em));
        }
        run.width = pen / scale;
        run
    }
}
