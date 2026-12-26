//! The chart's font face read straight from its TrueType tables: character map, advances, line
//! metrics and `glyf` outlines scaled to pixels per em, with no hinting.

use ab_glyph_rasterizer::{Point, point};

/// Nesting depth past which a composite glyph is treated as malformed.
const MAX_COMPONENT_DEPTH: u8 = 8;
/// Characters whose glyphs are looked up once, when the face is read.
const ASCII: usize = 128;

/// The face could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceError;

/// A glyph's index in the face; 0 is the missing glyph.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlyphId(pub u16);

/// Line metrics in pixels at a size, as the `hhea` table gives them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    /// Above the baseline, positive.
    pub ascent: f32,
    /// Below the baseline, negative.
    pub descent: f32,
    /// Extra space between lines.
    pub gap: f32,
}

/// One segment of a glyph outline in device pixels, y growing downwards.
#[derive(Clone, Copy, Debug)]
pub enum Segment {
    /// A straight edge.
    Line(Point, Point),
    /// A quadratic curve through one control point.
    Quad(Point, Point, Point),
}

/// A glyph outline as closed segments, flipped from font units (y up) to the texel grid.
#[derive(Clone, Debug, Default)]
pub struct Outline {
    /// Segments of every contour, each contour closed.
    pub segments: Vec<Segment>,
}

impl Outline {
    /// Bounds of every point, control points included, rounded out to whole pixels.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut bounds: Option<(f32, f32, f32, f32)> = None;
        let mut take = |p: Point| {
            bounds = Some(match bounds {
                Some((x0, y0, x1, y1)) => (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)),
                None => (p.x, p.y, p.x, p.y),
            });
        };
        for segment in &self.segments {
            match *segment {
                Segment::Line(a, b) => [a, b].into_iter().for_each(&mut take),
                Segment::Quad(a, b, c) => [a, b, c].into_iter().for_each(&mut take),
            }
        }
        bounds.map(|(x0, y0, x1, y1)| (x0.floor(), y0.floor(), x1.ceil(), y1.ceil()))
    }

    // One closed contour: neighbouring off-curve points have an on-curve one implied midway
    fn contour(&mut self, points: &[Corner]) {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let (start, rest) = if first.on {
            (first.at, &points[1..])
        } else if last.on {
            (last.at, &points[..points.len() - 1])
        } else {
            (midway(last.at, first.at), points)
        };
        let mut pen = start;
        let mut control: Option<Point> = None;
        for p in rest {
            match (control, p.on) {
                (None, true) => {
                    self.segments.push(Segment::Line(pen, p.at));
                    pen = p.at;
                }
                (None, false) => control = Some(p.at),
                (Some(c), true) => {
                    self.segments.push(Segment::Quad(pen, c, p.at));
                    pen = p.at;
                    control = None;
                }
                (Some(c), false) => {
                    let mid = midway(c, p.at);
                    self.segments.push(Segment::Quad(pen, c, mid));
                    pen = mid;
                    control = Some(p.at);
                }
            }
        }
        match control {
            Some(c) => self.segments.push(Segment::Quad(pen, c, start)),
            None if pen != start => self.segments.push(Segment::Line(pen, start)),
            None => {}
        }
    }
}

/// A point of a contour in device pixels, on the curve or steering it.
#[derive(Clone, Copy, Debug)]
struct Corner {
    at: Point,
    on: bool,
}

fn midway(a: Point, b: Point) -> Point {
    point((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// An affine map from font units to pixels: `[xx, yx, xy, yy, dx, dy]`.
#[derive(Clone, Copy, Debug)]
struct Affine([f32; 6]);

impl Affine {
    fn scale(s: f32) -> Self {
        Self([s, 0.0, 0.0, s, 0.0, 0.0])
    }

    // Font units grow upwards, texels downwards
    fn apply(&self, x: f32, y: f32) -> Point {
        let [xx, yx, xy, yy, dx, dy] = self.0;
        point(xx * x + xy * y + dx, -(yx * x + yy * y + dy))
    }

    // A component's own transform and offset, applied before this one
    fn then_component(&self, [xx, yx, xy, yy, dx, dy]: [f32; 6]) -> Self {
        let [a, b, c, d, e, f] = self.0;
        Self([
            a * xx + c * yx,
            b * xx + d * yx,
            a * xy + c * yy,
            b * xy + d * yy,
            a * dx + c * dy + e,
            b * dx + d * dy + f,
        ])
    }
}

/// Big-endian numbers read one after another; every read past the end is `None`.
#[derive(Clone, Copy)]
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], at: usize) -> Self {
        Self { data, at }
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let bytes = self.data.get(self.at..)?.first_chunk::<N>()?;
        self.at += N;
        Some(*bytes)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[b]| b)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_be_bytes)
    }

    fn i16(&mut self) -> Option<i16> {
        self.take().map(i16::from_be_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_be_bytes)
    }

    // A signed fixed-point number with 14 fraction bits
    fn f2dot14(&mut self) -> Option<f32> {
        self.i16().map(|v| f32::from(v) / 16384.0)
    }
}

/// A TrueType face over embedded bytes.
pub struct Face {
    glyf: &'static [u8],
    loca: &'static [u8],
    hmtx: &'static [u8],
    // The Unicode map, segments of 16-bit characters
    cmap: &'static [u8],
    ascii: [GlyphId; ASCII],
    long_offsets: bool,
    advances: usize,
    glyphs: usize,
    units_per_em: f32,
    line: Line,
}

impl Face {
    /// Reads the tables the chart needs; a face without them is an error.
    pub fn new(data: &'static [u8]) -> Result<Self, FaceError> {
        Self::read(data).ok_or(FaceError)
    }

    fn read(data: &'static [u8]) -> Option<Self> {
        let head = table(data, b"head")?;
        let hhea = table(data, b"hhea")?;
        let units_per_em = f32::from(Reader::new(head, 18).u16()?);
        if units_per_em <= 0.0 {
            return None;
        }
        let mut lines = Reader::new(hhea, 4);
        let mut face = Self {
            glyf: table(data, b"glyf")?,
            loca: table(data, b"loca")?,
            hmtx: table(data, b"hmtx")?,
            cmap: segment_map(table(data, b"cmap")?)?,
            ascii: [GlyphId::default(); ASCII],
            long_offsets: Reader::new(head, 50).i16()? != 0,
            advances: usize::from(Reader::new(hhea, 34).u16()?),
            glyphs: usize::from(Reader::new(table(data, b"maxp")?, 4).u16()?),
            units_per_em,
            line: Line {
                ascent: f32::from(lines.i16()?),
                descent: f32::from(lines.i16()?),
                gap: f32::from(lines.i16()?),
            },
        };
        for code in 0..ASCII {
            face.ascii[code] = face.lookup(code as u16).unwrap_or_default();
        }
        Some(face)
    }

    /// Glyphs in the face.
    pub fn glyphs(&self) -> usize {
        self.glyphs
    }

    /// Whether the face draws a character.
    pub fn has(&self, c: char) -> bool {
        self.glyph_id(c) != GlyphId::default()
    }

    /// The glyph of a character, or the missing glyph.
    pub fn glyph_id(&self, c: char) -> GlyphId {
        let code = u32::from(c);
        match self.ascii.get(code as usize) {
            Some(id) => *id,
            None => u16::try_from(code)
                .ok()
                .and_then(|code| self.lookup(code))
                .unwrap_or_default(),
        }
    }

    fn lookup(&self, code: u16) -> Option<GlyphId> {
        let twice = usize::from(Reader::new(self.cmap, 6).u16()?);
        // End codes, a padding word, start codes, deltas and glyph array offsets, in that order
        let word = |at: usize| Reader::new(self.cmap, 14 + at).u16();
        for at in (0..twice).step_by(2) {
            if word(at)? < code {
                continue;
            }
            let start = word(twice + 2 + at)?;
            if start > code {
                return None;
            }
            let delta = word(2 * twice + 2 + at)?;
            let offset_at = 3 * twice + 2 + at;
            let glyph = match word(offset_at)? {
                0 => code.wrapping_add(delta),
                // The offset counts from where it stands itself
                offset => {
                    match word(offset_at + usize::from(offset) + 2 * usize::from(code - start))? {
                        0 => return None,
                        glyph => glyph.wrapping_add(delta),
                    }
                }
            };
            return Some(GlyphId(glyph));
        }
        None
    }

    /// Line metrics at `ppem` pixels per em.
    pub fn line(&self, ppem: f32) -> Line {
        let s = ppem / self.units_per_em;
        Line {
            ascent: self.line.ascent * s,
            descent: self.line.descent * s,
            gap: self.line.gap * s,
        }
    }

    /// Advance width at `ppem` pixels per em.
    pub fn advance(&self, glyph: GlyphId, ppem: f32) -> f32 {
        // Glyphs past the last advance repeat it
        let at = usize::from(glyph.0).min(self.advances.saturating_sub(1));
        let units = Reader::new(self.hmtx, at * 4).u16().unwrap_or(0);
        f32::from(units) * ppem / self.units_per_em
    }

    /// The glyph's outline at `ppem` pixels per em; `None` for an empty or unreadable glyph.
    pub fn outline(&self, glyph: GlyphId, ppem: f32) -> Option<Outline> {
        let mut outline = Outline::default();
        let map = Affine::scale(ppem / self.units_per_em);
        self.draw(glyph, map, 0, &mut outline)?;
        (!outline.segments.is_empty()).then_some(outline)
    }

    fn glyph_data(&self, glyph: GlyphId) -> Option<&'static [u8]> {
        let i = usize::from(glyph.0);
        let (from, to) = if self.long_offsets {
            let mut r = Reader::new(self.loca, i * 4);
            (r.u32()? as usize, r.u32()? as usize)
        } else {
            let mut r = Reader::new(self.loca, i * 2);
            (usize::from(r.u16()?) * 2, usize::from(r.u16()?) * 2)
        };
        self.glyf.get(from..to).filter(|d| !d.is_empty())
    }

    fn draw(&self, glyph: GlyphId, map: Affine, depth: u8, out: &mut Outline) -> Option<()> {
        let data = self.glyph_data(glyph)?;
        let contours = Reader::new(data, 0).i16()?;
        // The contour count and the four bounds come first
        let body = Reader::new(data, 10);
        match usize::try_from(contours) {
            Ok(n) => simple(body, n, map, out),
            Err(_) if depth < MAX_COMPONENT_DEPTH => self.composite(body, map, depth, out),
            Err(_) => None,
        }
    }

    fn composite(
        &self,
        mut r: Reader<'_>,
        map: Affine,
        depth: u8,
        out: &mut Outline,
    ) -> Option<()> {
        const WORDS: u16 = 1;
        const OFFSETS: u16 = 1 << 1;
        const ONE_SCALE: u16 = 1 << 3;
        const MORE: u16 = 1 << 5;
        const TWO_SCALES: u16 = 1 << 6;
        const MATRIX: u16 = 1 << 7;
        loop {
            let flags = r.u16()?;
            let glyph = GlyphId(r.u16()?);
            // Point-matched anchors need hinted point positions; the embedded face has none
            if flags & OFFSETS == 0 {
                return None;
            }
            let (dx, dy) = if flags & WORDS != 0 {
                (f32::from(r.i16()?), f32::from(r.i16()?))
            } else {
                (f32::from(r.u8()? as i8), f32::from(r.u8()? as i8))
            };
            let [xx, yx, xy, yy] = if flags & ONE_SCALE != 0 {
                let s = r.f2dot14()?;
                [s, 0.0, 0.0, s]
            } else if flags & TWO_SCALES != 0 {
                [r.f2dot14()?, 0.0, 0.0, r.f2dot14()?]
            } else if flags & MATRIX != 0 {
                [r.f2dot14()?, r.f2dot14()?, r.f2dot14()?, r.f2dot14()?]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            self.draw(
                glyph,
                map.then_component([xx, yx, xy, yy, dx, dy]),
                depth + 1,
                out,
            )?;
            if flags & MORE == 0 {
                return Some(());
            }
        }
    }
}

// Contour ends, instructions, packed flags, then packed x and y steps
fn simple(mut r: Reader<'_>, contours: usize, map: Affine, out: &mut Outline) -> Option<()> {
    const ON_CURVE: u8 = 1;
    const X_BYTE: u8 = 1 << 1;
    const Y_BYTE: u8 = 1 << 2;
    const REPEAT: u8 = 1 << 3;
    const X_SAME: u8 = 1 << 4;
    const Y_SAME: u8 = 1 << 5;
    let ends: Vec<usize> = (0..contours)
        .map(|_| r.u16().map(usize::from))
        .collect::<Option<_>>()?;
    let count = ends.last()? + 1;
    r.at += usize::from(r.u16()?);
    let mut flags: Vec<u8> = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = r.u8()?;
        let times = if flag & REPEAT != 0 { r.u8()? } else { 0 };
        flags.extend(std::iter::repeat_n(flag, usize::from(times) + 1));
    }
    flags.truncate(count);
    let xs = steps(&mut r, &flags, X_BYTE, X_SAME)?;
    let ys = steps(&mut r, &flags, Y_BYTE, Y_SAME)?;
    let points: Vec<Corner> = xs
        .into_iter()
        .zip(ys)
        .zip(&flags)
        .map(|((x, y), flag)| Corner {
            at: map.apply(x, y),
            on: flag & ON_CURVE != 0,
        })
        .collect();
    let mut first = 0;
    for last in ends {
        out.contour(points.get(first..=last)?);
        first = last + 1;
    }
    Some(())
}

// One axis of the points: a byte with its sign in the flag, a repeat of the last value, or a word
fn steps(r: &mut Reader<'_>, flags: &[u8], byte: u8, same: u8) -> Option<Vec<f32>> {
    let mut at = 0_i16;
    let mut out = Vec::with_capacity(flags.len());
    for flag in flags {
        let step = match (flag & byte != 0, flag & same != 0) {
            (true, true) => i16::from(r.u8()?),
            (true, false) => -i16::from(r.u8()?),
            (false, true) => 0,
            (false, false) => r.i16()?,
        };
        at = at.wrapping_add(step);
        out.push(f32::from(at));
    }
    Some(out)
}

fn table(data: &'static [u8], tag: &[u8; 4]) -> Option<&'static [u8]> {
    let count = Reader::new(data, 4).u16()?;
    for i in 0..usize::from(count) {
        let mut r = Reader::new(data, 12 + i * 16);
        if r.take::<4>()? == *tag {
            r.at += 4;
            let (offset, length) = (r.u32()? as usize, r.u32()? as usize);
            return data.get(offset..offset.checked_add(length)?);
        }
    }
    None
}

// The first map that lists segments of 16-bit characters (format 4), which every face covering
// the basic plane carries
fn segment_map(cmap: &'static [u8]) -> Option<&'static [u8]> {
    let count = Reader::new(cmap, 2).u16()?;
    (0..usize::from(count)).find_map(|i| {
        let offset = Reader::new(cmap, 8 + i * 8).u32()? as usize;
        let map = cmap.get(offset..)?;
        (Reader::new(map, 0).u16()? == 4).then_some(map)
    })
}
