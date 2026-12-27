//! Exports of the scene frames: triangles over a glyph atlas for hosts that draw with GPU
//! vertex lists. A frame is 0 (base then overlay) or 1 (live, then top and pointer).

use std::ptr;

use crate::abi::{with, word};
use crate::host::ChartHost;
use crate::host::scenes::{BATCH_WORDS, SceneFrame};

fn frame<T>(
    handle: *mut ChartHost,
    which: u32,
    fallback: T,
    f: impl FnOnce(&SceneFrame) -> T,
) -> T {
    with(handle, None, |h| h.scene_frame(which).map(f)).unwrap_or(fallback)
}

/// Builds the scene frames for `scale` device pixels per logical pixel; bit 1 ready (without
/// it draw the layered frames), 2 the base was built again, 4 the atlas image changed,
/// 8 some words wait for a picture from the host.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_render_scenes(handle: *mut ChartHost, scale: f64) -> u32 {
    with(handle, 0, |h| h.render_scenes(scale))
}

/// Writes the words the chart's face cannot write to the text output, as a JSON list of `text` and
/// `px`, the font size in device pixels; how many there are.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_wanted_texts(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.wanted_texts()))
}

/// Takes the picture of the first wanted word: `width * height` bytes of coverage in the text
/// input, how far right of the pen and below the baseline it starts, and how far it moves the
/// pen, all in device pixels. An empty picture leaves the word blank. 1 when it was taken; build
/// the scenes again after the last one.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_supply_text(
    handle: *mut ChartHost,
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    advance: f64,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.supply_text((width, height), (left, top), advance))
    })
}

/// Vertex count of a scene frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_vertex_count(handle: *mut ChartHost, which: u32) -> u32 {
    frame(handle, which, 0, |f| word(f.colors.len()))
}

/// Vertex positions, `x y` f32 pairs in logical pixels.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_positions(handle: *mut ChartHost, which: u32) -> *const f32 {
    frame(handle, which, ptr::null(), |f| f.positions.as_ptr())
}

/// Atlas texels, `u v` f32 pairs in atlas pixels.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_uvs(handle: *mut ChartHost, which: u32) -> *const f32 {
    frame(handle, which, ptr::null(), |f| f.uvs.as_ptr())
}

/// Vertex colors, `0xaarrggbb`.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_colors(handle: *mut ChartHost, which: u32) -> *const u32 {
    frame(handle, which, ptr::null(), |f| f.colors.as_ptr())
}

/// Index count of a scene frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_index_count(handle: *mut ChartHost, which: u32) -> u32 {
    frame(handle, which, 0, |f| word(f.indices.len()))
}

/// Indices, u16, each counted from its batch's first vertex.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_indices(handle: *mut ChartHost, which: u32) -> *const u16 {
    frame(handle, which, ptr::null(), |f| f.indices.as_ptr())
}

/// Batch count of a scene frame; each batch is eight u32 words.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_batch_count(handle: *mut ChartHost, which: u32) -> u32 {
    frame(handle, which, 0, |f| word(f.batches.len() / BATCH_WORDS))
}

/// Batches: first index, index count, first vertex, vertex count, clip left, top, width and
/// height in device pixels.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_batches(handle: *mut ChartHost, which: u32) -> *const u32 {
    frame(handle, which, ptr::null(), |f| f.batches.as_ptr())
}

/// The batch where the frame's second part starts.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_scene_split(handle: *mut ChartHost, which: u32) -> u32 {
    frame(handle, which, 0, |f| word(f.split))
}

/// The glyph atlas as premultiplied `r g b a` bytes, 1024 texels wide.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_atlas_rgba(handle: *mut ChartHost) -> *const u8 {
    with(handle, ptr::null(), |h| {
        h.scenes().map_or(ptr::null(), |s| s.atlas_rgba().as_ptr())
    })
}

/// Rows of the atlas image.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_atlas_rows(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.scenes().map_or(0, |s| s.atlas_rows()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{nalgo_chart_free, nalgo_chart_new, nalgo_chart_resize};

    #[test]
    fn scene_exports_answer_zero_for_bad_handles_and_frames() {
        let null = ptr::null_mut();
        assert_eq!(nalgo_chart_render_scenes(null, 1.0), 0);
        assert!(nalgo_chart_atlas_rgba(null).is_null());
        let h = nalgo_chart_new();
        assert_eq!(nalgo_chart_scene_vertex_count(h, 0), 0);
        nalgo_chart_resize(h, 300.0, 200.0);
        assert_eq!(nalgo_chart_render_scenes(h, 2.0) & 1, 1);
        assert!(nalgo_chart_atlas_rows(h) >= 64);
        assert!(!nalgo_chart_atlas_rgba(h).is_null());
        assert!(nalgo_chart_scene_batch_count(h, 0) > 0);
        assert!(!nalgo_chart_scene_batches(h, 0).is_null());
        assert_eq!(nalgo_chart_scene_index_count(h, 7), 0);
        assert!(nalgo_chart_scene_colors(h, 7).is_null());
        nalgo_chart_free(h);
    }
}
