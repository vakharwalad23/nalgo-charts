//! The exported functions. Every call takes the handle `nalgo_chart_new` returned, checks it for
//! null and catches panics, so a bad call answers zero instead of tearing down the app.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use crate::host::{ChartHost, KeyMods};

pub(crate) fn with<T>(
    handle: *mut ChartHost,
    fallback: T,
    f: impl FnOnce(&mut ChartHost) -> T,
) -> T {
    if handle.is_null() {
        return fallback;
    }
    // SAFETY: a non-null handle comes from `nalgo_chart_new` and lives until `nalgo_chart_free`;
    // the Dart side owns it from one isolate, so no other reference exists during the call.
    let host = unsafe { &mut *handle };
    catch_unwind(AssertUnwindSafe(|| f(host))).unwrap_or(fallback)
}

pub(crate) fn len(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

pub(crate) fn word(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A new chart; free it with `nalgo_chart_free`.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_new() -> *mut ChartHost {
    catch_unwind(|| Box::into_raw(Box::new(ChartHost::new()))).unwrap_or(ptr::null_mut())
}

/// Frees a chart; the handle is invalid afterwards.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_free(handle: *mut ChartHost) {
    if handle.is_null() {
        return;
    }
    // SAFETY: the handle came from `Box::into_raw` in `nalgo_chart_new` and is freed only once.
    drop(unsafe { Box::from_raw(handle) });
}

/// The number input of `len` f64 values the next load reads.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_numbers(handle: *mut ChartHost, n: u32) -> *mut f64 {
    with(handle, ptr::null_mut(), |h| h.numbers(len(n)).as_mut_ptr())
}

/// The text input of `len` bytes the next call that reads text reads.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_text_input(handle: *mut ChartHost, n: u32) -> *mut u8 {
    with(handle, ptr::null_mut(), |h| {
        h.text_input(len(n)).as_mut_ptr()
    })
}

/// Starts over with the timeframe in the text input; 1 when it was readable.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_configure(
    handle: *mut ChartHost,
    period_ms: f64,
    tf_len: u32,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.configure(period_ms, len(tf_len)))
    })
}

/// Sets the eight theme colors, each `0xrrggbbaa`.
#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_theme(
    handle: *mut ChartHost,
    bg: u32,
    grid: u32,
    text: u32,
    muted: u32,
    up: u32,
    down: u32,
    accent: u32,
    line: u32,
) {
    with(handle, (), |h| {
        h.set_theme([bg, grid, text, muted, up, down, accent, line]);
    });
}

/// Sets the size in logical pixels.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_resize(handle: *mut ChartHost, width: f64, height: f64) {
    with(handle, (), |h| h.resize(width, height));
}

/// Replaces the bars with `count` bars from the number input.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_load(handle: *mut ChartHost, count: u32, last_forming: u32) {
    with(handle, (), |h| h.load(len(count), last_forming != 0));
}

/// Adds or replaces a compare series: `id\tlabel` in the text input, `count` bars in the
/// number input, colour `0xrrggbbaa`; 1 when stored.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_compare(
    handle: *mut ChartHost,
    text_len: u32,
    count: u32,
    color: u32,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_compare(len(text_len), len(count), color))
    })
}

/// Removes the compare series whose id is in the text input; 1 when one was removed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_remove_compare(handle: *mut ChartHost, id_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.remove_compare(len(id_len))))
}

/// A trade on the compare series whose id is in the text input; 1 when it changed the chart.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_compare_tick(
    handle: *mut ChartHost,
    id_len: u32,
    at_ms: f64,
    price: f64,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.compare_tick(len(id_len), at_ms, price))
    })
}

/// Starts replay at the last bar opened at or before `at_ms`; 1 when started.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_start_replay(handle: *mut ChartHost, at_ms: f64) -> u32 {
    with(handle, 0, |h| u32::from(h.start_replay(at_ms)))
}

/// Shows the next replay bar; stepping onto the last bar ends replay. 1 when it changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_step(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.replay_step()))
}

/// Hides the newest replay bar; 1 when it changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_back(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.replay_back()))
}

/// Ends replay; 1 when it was replaying.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_stop_replay(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.stop_replay()))
}

/// Turns replay pick mode on (1) or off (0): the next press starts replay at its bar.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_replay_pick(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_replay_pick(on != 0));
}

/// Bars shown while replaying, 0 when not replaying.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_replay_shown(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| h.replay_shown())
}

/// Adds or replaces an alert from `id\tlabel\tprice\ttriggered` in the text input; 1 when
/// stored.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_alert(handle: *mut ChartHost, text_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_alert(len(text_len))))
}

/// Removes the alert whose id is in the text input; 1 when one was removed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_remove_alert(handle: *mut ChartHost, id_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.remove_alert(len(id_len))))
}

/// Takes back the last drawing change; 1 when the drawings changed and need saving.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_undo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.undo()))
}

/// Makes the last undone drawing change again; 1 when the drawings changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_redo(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.redo()))
}

/// Keeps a copy of the selected drawing; 1 when one was selected.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_copy_drawing(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.copy_drawing()))
}

/// Pastes the copied drawing 5 bars later; 1 when the drawings changed.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_paste_drawing(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.paste_drawing()))
}

/// Replaces the newest stretch of bars with `count` fresh ones from the number input, keeping
/// the view; 0 when they do not reach back to the bars held, so the host loads instead.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_catch_up(
    handle: *mut ChartHost,
    count: u32,
    last_forming: u32,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.catch_up(len(count), last_forming != 0))
    })
}

/// Adds `count` older bars from the number input; returns how many were new.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_prepend(handle: *mut ChartHost, count: u32) -> u32 {
    with(handle, 0, |h| word(h.prepend(len(count))))
}

/// A trade; flags 1 repaint and 64 when it fired alerts or moved the selected pattern, whose
/// events wait in the queue.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_tick(
    handle: *mut ChartHost,
    at_ms: f64,
    price: f64,
    volume: f64,
) -> u32 {
    with(handle, 0, |h| h.tick(at_ms, price, volume).0)
}

/// A key press whose code is in the text input; returns flags.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_key(
    handle: *mut ChartHost,
    code_len: u32,
    mods: u32,
    repeat: u32,
) -> u32 {
    with(handle, 0, |h| {
        h.key(len(code_len), KeyMods(mods), repeat != 0).0
    })
}

/// Fits the latest bars again.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_reset_view(handle: *mut ChartHost) {
    with(handle, (), ChartHost::reset_view);
}

/// Draws a frame and returns its word count.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_render(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.render()))
}

/// The words of the last frame, valid until the next render.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_words(handle: *mut ChartHost) -> *const u32 {
    with(handle, ptr::null(), |h| h.frame().words.as_ptr())
}

/// The text bytes of the last frame, valid until the next render.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_text(handle: *mut ChartHost) -> *const u8 {
    with(handle, ptr::null(), |h| h.frame().text.as_ptr())
}

/// The length of the last frame's text bytes.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_text_len(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| word(h.frame().text.len()))
}

/// Draws the layered frames; 1 when the base was drawn again and must replace the kept image.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_render_layers(handle: *mut ChartHost) -> u32 {
    with(handle, 0, |h| u32::from(h.render_layers()))
}

/// The word where the second part of a layered frame starts: the overlay in the base (0), the
/// top in the live frame (1). Valid until the next `render_layers`.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_layer_split(handle: *mut ChartHost, layer: u32) -> u32 {
    with(handle, 0, |h| word(h.layer_split(layer)))
}

/// The words of a layered frame (0 base, 1 live), valid until the next `render_layers`.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_layer_words(handle: *mut ChartHost, layer: u32) -> *const u32 {
    with(handle, ptr::null(), |h| {
        h.layer_frame(layer)
            .map_or(ptr::null(), |f| f.words.as_ptr())
    })
}

/// The word count of a layered frame (0 base, 1 live).
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_layer_word_count(handle: *mut ChartHost, layer: u32) -> u32 {
    with(handle, 0, |h| {
        h.layer_frame(layer).map_or(0, |f| word(f.words.len()))
    })
}

/// The text bytes of a layered frame (0 base, 1 live).
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_layer_text(handle: *mut ChartHost, layer: u32) -> *const u8 {
    with(handle, ptr::null(), |h| {
        h.layer_frame(layer)
            .map_or(ptr::null(), |f| f.text.as_ptr())
    })
}

/// The length of a layered frame's text bytes (0 base, 1 live).
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_layer_text_len(handle: *mut ChartHost, layer: u32) -> u32 {
    with(handle, 0, |h| {
        h.layer_frame(layer).map_or(0, |f| word(f.text.len()))
    })
}

/// The stored height share of the pane whose indicator id is the first `id_len` bytes of the text
/// input; NaN when it takes the default.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_pane_share(handle: *mut ChartHost, id_len: u32) -> f64 {
    with(handle, f64::NAN, |h| h.pane_share(len(id_len)))
}

/// Stores the height share of the pane whose indicator id is in the text input; NaN returns it to
/// the default. 1 when stored.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_pane_share(
    handle: *mut ChartHost,
    id_len: u32,
    share: f64,
) -> u32 {
    with(handle, 0, |h| {
        u32::from(h.set_pane_share(len(id_len), share))
    })
}

/// Sets the time the bar-close countdown reads; 1 when its text changed and a frame is due.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_now(handle: *mut ChartHost, now_ms: f64) -> u32 {
    with(handle, 0, |h| u32::from(h.set_now(now_ms)))
}

/// Picks the drawing tool stored under the name in the text input (`segment`,
/// `nalgoLongPosition`); an empty or unknown name stops drawing. 1 when a tool is in use.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_tool(handle: *mut ChartHost, name_len: u32) -> u32 {
    with(handle, 0, |h| u32::from(h.set_tool(len(name_len))))
}

/// Sets the magnet that snaps drawing points and the crosshair: 0 off, 1 weak, 2 strong.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_magnet(handle: *mut ChartHost, mode: u32) {
    with(handle, (), |h| h.set_magnet(mode));
}

/// Shows the visible range volume profile in `rows` rows, clamped to 4 to 200; 0 hides it.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_volume_profile(handle: *mut ChartHost, rows: u32) {
    with(handle, (), |h| h.set_volume_profile(rows));
}

/// Turns mesh mode on (1) or off (0): rectangles and thin solid lines come as triangles.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_set_mesh(handle: *mut ChartHost, on: u32) {
    with(handle, (), |h| h.set_mesh(on != 0));
}

/// The vertex positions (`x y` as `f32`) of a frame: 0 base, 1 live, 2 the single frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_vertices(handle: *mut ChartHost, which: u32) -> *const f32 {
    with(handle, ptr::null(), |h| {
        h.output(which).map_or(ptr::null(), |f| f.vertices.as_ptr())
    })
}

/// The vertex colors (`0xaarrggbb`) of a frame: 0 base, 1 live, 2 the single frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_vertex_colors(handle: *mut ChartHost, which: u32) -> *const u32 {
    with(handle, ptr::null(), |h| {
        h.output(which).map_or(ptr::null(), |f| f.colors.as_ptr())
    })
}

/// The triangle indices (`u16`, counted from each run's first vertex) of a frame: 0 base, 1 live,
/// 2 the single frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_vertex_indices(handle: *mut ChartHost, which: u32) -> *const u16 {
    with(handle, ptr::null(), |h| {
        h.output(which).map_or(ptr::null(), |f| f.indices.as_ptr())
    })
}

/// The index count of a frame: 0 base, 1 live, 2 the single frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_index_count(handle: *mut ChartHost, which: u32) -> u32 {
    with(handle, 0, |h| {
        h.output(which).map_or(0, |f| word(f.index_count()))
    })
}

/// The vertex count of a frame: 0 base, 1 live, 2 the single frame.
#[unsafe(no_mangle)]
pub extern "C" fn nalgo_chart_vertex_count(handle: *mut ChartHost, which: u32) -> u32 {
    with(handle, 0, |h| {
        h.output(which).map_or(0, |f| word(f.vertex_count()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi_input::nalgo_chart_pointer;
    use crate::abi_look::{nalgo_chart_set_chart_type, nalgo_chart_set_scale_mode};

    #[test]
    fn the_exports_drive_a_chart_end_to_end() {
        let h = nalgo_chart_new();
        assert!(!h.is_null());
        nalgo_chart_resize(h, 640.0, 400.0);
        let n = 50;
        let input = nalgo_chart_numbers(h, n * 6);
        // SAFETY: the host just sized the input to n * 6 values.
        let values = unsafe { std::slice::from_raw_parts_mut(input, len(n * 6)) };
        for (i, bar) in values.as_chunks_mut::<6>().0.iter_mut().enumerate() {
            let t = 1_792_122_300_000.0 + i as f64 * 60_000.0;
            bar.copy_from_slice(&[t, 100.0, 101.0, 99.0, 100.5, 10.0]);
        }
        nalgo_chart_load(h, n, 1);
        let words = nalgo_chart_render(h);
        assert!(words > 0);
        assert!(!nalgo_chart_words(h).is_null());
        assert!(nalgo_chart_text_len(h) > 0);
        assert_eq!(nalgo_chart_tick(h, 1_792_125_300_000.0, 100.7, 1.0), 129);
        assert_ne!(nalgo_chart_pointer(h, 1, 1, 0, 300.0, 200.0, 0.0) & 1, 0);
        assert_eq!(nalgo_chart_render_layers(h), 1);
        assert!(nalgo_chart_layer_word_count(h, 0) > nalgo_chart_layer_word_count(h, 1));
        assert!(!nalgo_chart_layer_words(h, 1).is_null());
        assert!(nalgo_chart_layer_text_len(h, 1) > 0);
        assert!(!nalgo_chart_layer_text(h, 0).is_null());
        assert_eq!(nalgo_chart_pointer(h, 1, 1, 0, 310.0, 210.0, 1.0) & 1, 1);
        assert_eq!(nalgo_chart_render_layers(h), 0);
        assert_eq!(nalgo_chart_layer_word_count(h, 2), 0);
        assert_eq!(nalgo_chart_vertex_count(h, 2), 0);
        nalgo_chart_set_scale_mode(h, 1);
        assert_eq!(
            nalgo_chart_render_layers(h),
            1,
            "a log scale draws the base again"
        );
        nalgo_chart_set_scale_mode(h, 0);
        nalgo_chart_set_chart_type(h, 4);
        assert_eq!(
            nalgo_chart_render_layers(h),
            1,
            "a line series draws the base again"
        );
        nalgo_chart_set_chart_type(h, 0);
        nalgo_chart_set_mesh(h, 1);
        assert!(nalgo_chart_render(h) > 0);
        assert!(nalgo_chart_vertex_count(h, 2) > 0);
        assert!(!nalgo_chart_vertices(h, 2).is_null());
        assert!(!nalgo_chart_vertex_colors(h, 2).is_null());
        assert!(!nalgo_chart_vertex_indices(h, 2).is_null());
        assert_eq!(
            nalgo_chart_index_count(h, 2) * 2,
            nalgo_chart_vertex_count(h, 2) * 3
        );
        assert_eq!(nalgo_chart_render_layers(h), 1);
        assert!(nalgo_chart_vertex_count(h, 0) > nalgo_chart_vertex_count(h, 1));
        assert!(nalgo_chart_vertices(h, 3).is_null());
        nalgo_chart_free(h);
    }

    #[test]
    fn a_null_handle_answers_zero() {
        let h = ptr::null_mut();
        assert_eq!(nalgo_chart_render(h), 0);
        assert!(nalgo_chart_numbers(h, 6).is_null());
        assert_eq!(nalgo_chart_configure(h, 60_000.0, 2), 0);
        assert_eq!(nalgo_chart_render_layers(h), 0);
        assert!(nalgo_chart_layer_words(h, 0).is_null());
        nalgo_chart_set_mesh(h, 1);
        nalgo_chart_set_scale_mode(h, 2);
        nalgo_chart_set_chart_type(h, 3);
        nalgo_chart_set_magnet(h, 2);
        assert_eq!(nalgo_chart_set_now(h, 1.0), 0);
        assert!(nalgo_chart_pane_share(h, 1).is_nan());
        assert_eq!(nalgo_chart_set_pane_share(h, 1, 0.3), 0);
        assert_eq!(nalgo_chart_vertex_count(h, 2), 0);
        assert!(nalgo_chart_vertices(h, 0).is_null());
        assert!(nalgo_chart_vertex_colors(h, 1).is_null());
        assert!(nalgo_chart_vertex_indices(h, 2).is_null());
        assert_eq!(nalgo_chart_index_count(h, 0), 0);
        assert_eq!(nalgo_chart_set_alert(h, 4), 0);
        assert_eq!(nalgo_chart_remove_alert(h, 4), 0);
        nalgo_chart_free(h);
    }
}
