//! Scene frames: the layered frames as GPU triangles over one glyph atlas, laid out for a
//! host that draws with 16-bit indexed vertex lists (Flutter's `drawVertices`), so the whole
//! chart is a handful of draw calls and no text layout runs on the host.

use nalgo_charts::chart::Layer;
use nalgo_charts::json::Json;
use nalgo_charts::scene::{ATLAS_SIZE, Atlas, Picture, Scene};

use super::ChartHost;

/// Words per batch in `batches`: first index, index count, first vertex, vertex count, then
/// the clip in device pixels: left, top, width, height.
pub const BATCH_WORDS: usize = 8;
/// Atlas rows go to the host in bands of this many, so a few glyphs upload a small image.
const ATLAS_BAND: u32 = 64;

/// One scene frame in host order.
#[derive(Debug, Default)]
pub struct SceneFrame {
    scene: Scene,
    /// Vertex positions, `x y` pairs in logical pixels.
    pub positions: Vec<f32>,
    /// Atlas texels, `u v` pairs in atlas pixels.
    pub uvs: Vec<f32>,
    /// Vertex colors as `0xaarrggbb`.
    pub colors: Vec<u32>,
    /// Indices counted from each batch's first vertex.
    pub indices: Vec<u16>,
    /// `BATCH_WORDS` words per batch.
    pub batches: Vec<u32>,
    /// The batch where the second part starts: the overlay in the base, the top in the live.
    pub split: usize,
}

impl SceneFrame {
    fn finish(&mut self) {
        let s = &self.scene;
        self.positions.clear();
        self.uvs.clear();
        self.colors.clear();
        self.indices.clear();
        self.batches.clear();
        // One list at a time: each copy is a plain loop the compiler unrolls
        self.positions
            .extend(s.vertices.iter().flat_map(|v| [v.x, v.y]));
        self.uvs.extend(s.vertices.iter().flat_map(|v| [v.u, v.v]));
        self.colors.extend(s.vertices.iter().map(|v| {
            let [r, g, b, a] = v.color.to_le_bytes();
            u32::from_be_bytes([a, r, g, b])
        }));
        for (k, b) in s.batches.iter().enumerate() {
            let end = s
                .batches
                .get(k + 1)
                .map_or(s.vertices.len() as u32, |n| n.base);
            let first = self.indices.len() as u32;
            let run = s
                .indices
                .get(b.first as usize..(b.first + b.count) as usize)
                .unwrap_or_default();
            // A batch spans at most 65536 vertices from its base, so every index fits 16 bits
            self.indices.extend(run.iter().map(|i| (i - b.base) as u16));
            let c = b.clip;
            self.batches.extend_from_slice(&[
                first,
                b.count,
                b.base,
                end - b.base,
                c.x,
                c.y,
                c.width,
                c.height,
            ]);
        }
    }
}

/// The two scene frames, their atlas and what decides when the base is built again.
#[derive(Debug)]
pub struct Scenes {
    atlas: Atlas,
    /// The base then the overlay.
    pub base: SceneFrame,
    /// The live part, then the top and the pointer.
    pub live: SceneFrame,
    base_key: Option<(u64, u64)>,
    atlas_seen: Option<u64>,
    rgba: Vec<u8>,
    rows: u32,
}

/// Bits `render_scenes` answers.
pub struct SceneFlags;

impl SceneFlags {
    /// The scenes are ready; without it the host draws the layered frames.
    pub const READY: u32 = 1;
    /// The base was built again and replaces the kept one.
    pub const BASE: u32 = 2;
    /// The atlas image changed: read it with `atlas_rgba` before drawing.
    pub const ATLAS: u32 = 4;
    /// Some words need letters the chart's face lacks: read them with `wanted_texts`.
    pub const WANTED: u32 = 8;
}

impl Scenes {
    fn new() -> Option<Self> {
        Some(Self {
            atlas: Atlas::new().ok()?,
            base: SceneFrame::default(),
            live: SceneFrame::default(),
            base_key: None,
            atlas_seen: None,
            rgba: Vec::new(),
            rows: 0,
        })
    }

    /// The atlas rows the host needs, as premultiplied white `r g b a` texels, `ATLAS_SIZE`
    /// wide and `atlas_rows` high.
    pub fn atlas_rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Rows in `atlas_rgba`.
    pub fn atlas_rows(&self) -> u32 {
        self.rows
    }

    // The next scenes build the base again
    pub(super) fn forget_base(&mut self) {
        self.base_key = None;
    }

    fn sync_atlas(&mut self) -> bool {
        let used = self.atlas.used_rows();
        let rows = used
            .next_multiple_of(ATLAS_BAND)
            .clamp(ATLAS_BAND, ATLAS_SIZE);
        let dirty = self.atlas.take_dirty().is_some();
        let fresh = self.atlas_seen != Some(self.atlas.generation());
        if !dirty && !fresh && rows == self.rows {
            return false;
        }
        self.atlas_seen = Some(self.atlas.generation());
        self.rows = rows;
        let n = (rows * ATLAS_SIZE) as usize;
        self.rgba.clear();
        self.rgba.reserve(n * 4);
        for c in self.atlas.texels().iter().take(n) {
            self.rgba.extend_from_slice(&[*c, *c, *c, *c]);
        }
        true
    }
}

impl ChartHost {
    /// Builds the scene frames for a target of `scale` device pixels per logical pixel,
    /// answering `SceneFlags` bits; the base is built again only when its key or the scale
    /// changes.
    pub fn render_scenes(&mut self, scale: f64) -> u32 {
        if self.gpu.is_none() {
            self.gpu = Scenes::new().map(Box::new);
        }
        let Some(g) = self.gpu.as_deref_mut() else {
            return 0;
        };
        // Bars align to the pixels of the surface they are drawn on
        self.chart.set_device_scale(scale);
        let mut frame = self.chart.frame();
        let (w, h) = self.chart.size();
        let key = (self.chart.base_key(&frame), scale.to_bits());
        let mut flags = SceneFlags::READY;
        if g.base_key != Some(key) {
            g.atlas.trim();
            let b = &mut g.base.scene;
            b.begin(w, h, scale);
            self.chart
                .render_with(&mut b.painter(&mut g.atlas), &mut frame, Layer::Base);
            g.base.split = b.seal();
            self.chart
                .render_with(&mut b.painter(&mut g.atlas), &mut frame, Layer::Overlay);
            g.base.finish();
            g.base_key = Some(key);
            flags |= SceneFlags::BASE;
        }
        let l = &mut g.live.scene;
        l.begin(w, h, scale);
        self.chart
            .render_with(&mut l.painter(&mut g.atlas), &mut frame, Layer::Live);
        g.live.split = l.seal();
        self.chart
            .render_with(&mut l.painter(&mut g.atlas), &mut frame, Layer::Top);
        self.chart
            .render_with(&mut l.painter(&mut g.atlas), &mut frame, Layer::Pointer);
        g.live.finish();
        if g.sync_atlas() {
            flags |= SceneFlags::ATLAS;
        }
        if !g.atlas.wanted().is_empty() {
            flags |= SceneFlags::WANTED;
        }
        flags
    }

    /// Writes the words the scenes wait for to the text output, as a list of `text` and `px`, the
    /// font size in device pixels; how many there are.
    pub fn wanted_texts(&mut self) -> usize {
        let wanted = self.gpu.as_deref().map_or(&[][..], |g| g.atlas.wanted());
        let list = wanted
            .iter()
            .map(|w| {
                Json::object([
                    ("text", w.text.as_str().into()),
                    ("px", Json::Number(w.px())),
                ])
            })
            .collect();
        let count = wanted.len();
        self.write_out(&Json::List(list).to_string());
        count
    }

    /// Takes the picture of the first wanted word from the text input, a byte of coverage per
    /// device pixel; the next scenes draw it. False when it does not fit its size.
    pub fn supply_text(&mut self, size: (u32, u32), at: (i32, i32), advance: f64) -> bool {
        let (width, height) = size;
        let len = (width as usize).saturating_mul(height as usize);
        let (Some(g), Some(alpha)) = (self.gpu.as_deref_mut(), self.text.get(..len)) else {
            return false;
        };
        let taken = g.atlas.supply(&Picture {
            width,
            height,
            left: at.0,
            top: at.1,
            advance,
            alpha,
        });
        if taken {
            g.base_key = None;
        }
        taken
    }

    /// The scenes of the last `render_scenes`, if it was ready.
    pub fn scenes(&self) -> Option<&Scenes> {
        self.gpu.as_deref()
    }

    /// A scene frame: 0 base, 1 live.
    pub fn scene_frame(&self, which: u32) -> Option<&SceneFrame> {
        let g = self.gpu.as_deref()?;
        match which {
            0 => Some(&g.base),
            1 => Some(&g.live),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "host_scenes_tests.rs"]
mod tests;
