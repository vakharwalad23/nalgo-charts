//! A software rasteriser for the examples that write pictures: no antialiasing, as Flutter's
//! vertex path draws triangles.

use nalgo_charts_scene::{ATLAS_SIZE, Scene};

/// Pixel-center coverage of every triangle, the atlas sampled at the nearest texel, blended
/// source over in the target's own space as Skia and Impeller blend.
pub fn raster(scene: &Scene, atlas: &[u8], px: &mut [f32], w: usize) {
    let s = scene.scale() as f32;
    for b in &scene.batches {
        let tris = &scene.indices[b.first as usize..(b.first + b.count) as usize];
        let (cx0, cy0) = (b.clip.x as f32, b.clip.y as f32);
        let (cx1, cy1) = (cx0 + b.clip.width as f32, cy0 + b.clip.height as f32);
        for t in tris.chunks(3) {
            let v = [0, 1, 2].map(|k| scene.vertices[t[k] as usize]);
            let p = v.map(|v| (v.x * s, v.y * s));
            let area =
                (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
            if area.abs() < 1e-12 {
                continue;
            }
            let x0 = p
                .iter()
                .map(|q| q.0)
                .fold(f32::MAX, f32::min)
                .max(cx0)
                .floor() as i64;
            let x1 = p
                .iter()
                .map(|q| q.0)
                .fold(f32::MIN, f32::max)
                .min(cx1)
                .ceil() as i64;
            let y0 = p
                .iter()
                .map(|q| q.1)
                .fold(f32::MAX, f32::min)
                .max(cy0)
                .floor() as i64;
            let y1 = p
                .iter()
                .map(|q| q.1)
                .fold(f32::MIN, f32::max)
                .min(cy1)
                .ceil() as i64;
            for y in y0.max(0)..y1 {
                for x in x0.max(0)..x1 {
                    let c = (x as f32 + 0.5, y as f32 + 0.5);
                    if c.0 < cx0 || c.0 >= cx1 || c.1 < cy0 || c.1 >= cy1 {
                        continue;
                    }
                    let e = |a: (f32, f32), b: (f32, f32)| {
                        ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)) / area
                    };
                    let (l0, l1, l2) = (e(p[1], p[2]), e(p[2], p[0]), e(p[0], p[1]));
                    if l0 < 0.0 || l1 < 0.0 || l2 < 0.0 {
                        continue;
                    }
                    let u = l0 * v[0].u + l1 * v[1].u + l2 * v[2].u;
                    let vv = l0 * v[0].v + l1 * v[1].v + l2 * v[2].v;
                    let texel = (vv as usize).min(ATLAS_SIZE as usize - 1) * ATLAS_SIZE as usize
                        + (u as usize).min(ATLAS_SIZE as usize - 1);
                    let cover = f32::from(atlas[texel]) / 255.0;
                    // Only the alpha differs between the corners of a shaded triangle
                    let [r, g, bl, _] = v[0].color.to_le_bytes();
                    let a = v.map(|v| f32::from(v.color.to_le_bytes()[3]));
                    let alpha = (l0 * a[0] + l1 * a[1] + l2 * a[2]) / 255.0 * cover;
                    let o = (y as usize * w + x as usize) * 3;
                    for (k, ch) in [r, g, bl].into_iter().enumerate() {
                        px[o + k] = px[o + k] * (1.0 - alpha) + f32::from(ch) / 255.0 * alpha;
                    }
                }
            }
        }
    }
}
