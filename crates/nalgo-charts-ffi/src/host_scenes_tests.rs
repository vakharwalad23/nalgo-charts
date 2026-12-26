//! Tests of the scene frames.

use super::{BATCH_WORDS, SceneFlags};
use crate::Spot;
use crate::host::{BAR_FIELDS, ChartHost, Flags};

const OPEN: f64 = 1_792_122_300_000.0;

fn host_with_bars(n: usize) -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
    fill(&mut host, n);
    host
}

fn fill(host: &mut ChartHost, n: usize) {
    let input = host.numbers(n * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let mid = 24_500.0 + i as f64;
        bar.copy_from_slice(&[
            OPEN + i as f64 * 60_000.0,
            mid,
            mid + 5.0,
            mid - 5.0,
            mid + 1.0,
            100.0,
        ]);
    }
    host.load(n, true);
}

#[test]
fn scenes_keep_the_base_until_it_changes_and_send_the_atlas_once() {
    let mut host = host_with_bars(300);
    let first = host.render_scenes(2.0);
    assert_eq!(
        first,
        SceneFlags::READY | SceneFlags::BASE | SceneFlags::ATLAS
    );
    let s = host.scenes().unwrap();
    assert_eq!(s.atlas_rgba().len(), (s.atlas_rows() * 1024 * 4) as usize);
    assert!(s.base.batches.len() >= BATCH_WORDS);
    let base_vertices = s.base.positions.len();
    assert!(base_vertices > 2 * s.live.positions.len());
    // A hover moves only the pointer: the base stays, and its labels' glyphs join the atlas once
    host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
    assert_eq!(host.render_scenes(2.0) & SceneFlags::BASE, 0);
    assert_eq!(host.render_scenes(2.0), SceneFlags::READY);
    // A tick inside the forming bar keeps the base when the scales hold
    let t = host.tick(OPEN + 299.0 * 60_000.0 + 1_000.0, 24_799.0, 0.0);
    assert_ne!(t.0 & Flags::REDRAW, 0);
    assert_eq!(host.render_scenes(2.0) & SceneFlags::BASE, 0);
    // A new pixel ratio builds the base again
    assert_ne!(host.render_scenes(3.0) & SceneFlags::BASE, 0);
}

#[test]
fn a_new_timeframe_builds_the_base_again() {
    let mut h = ChartHost::new();
    h.resize(800.0, 500.0);
    for (tf, period) in [(b"1m", 60_000.0), (b"5m", 300_000.0)] {
        h.text_input(2).copy_from_slice(tf);
        assert!(h.configure(period, 2));
        fill(&mut h, 200);
        assert_ne!(h.render_scenes(2.0) & SceneFlags::BASE, 0, "{period}");
    }
}

#[test]
fn scene_frames_are_laid_out_for_sixteen_bit_vertex_lists() {
    let mut host = host_with_bars(300);
    host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
    host.render_scenes(1.0);
    for which in [0, 1] {
        let f = host.scene_frame(which).unwrap();
        let n = f.colors.len();
        assert_eq!((f.positions.len(), f.uvs.len()), (2 * n, 2 * n));
        assert!(f.split * BATCH_WORDS <= f.batches.len());
        let mut next_index = 0;
        for b in f.batches.chunks(BATCH_WORDS) {
            let (first, count, base, verts) = (b[0], b[1], b[2], b[3]);
            assert_eq!(first, next_index);
            next_index += count;
            let run = &f.indices[first as usize..(first + count) as usize];
            assert!(run.iter().all(|i| u32::from(*i) < verts));
            assert!((base + verts) as usize <= n);
            assert!(b[6] > 0 && b[7] > 0);
        }
        assert_eq!(next_index as usize, f.indices.len());
        // Every color is opaque or translucent ink, never a zero alpha left from a bad swap
        assert!(f.colors.iter().all(|c| c >> 24 != 0));
    }
    assert!(host.scene_frame(2).is_none());
}

#[test]
fn words_of_another_script_are_drawn_by_the_host() {
    let mut host = host_with_bars(300);
    let doc = "{\"words\":{\"open\":\"\u{59cb}\u{5024}\",\"oct\":\"10\u{6708}\"}}".as_bytes();
    host.text_input(doc.len()).copy_from_slice(doc);
    assert!(host.set_locale(doc.len()));
    assert_ne!(host.render_scenes(2.0) & SceneFlags::WANTED, 0);
    let wanted = host.wanted_texts();
    let list = std::str::from_utf8(host.out()).unwrap().to_owned();
    assert!(
        list.contains("{\"text\":\"\u{59cb}\u{5024}\",\"px\":22}"),
        "{list}"
    );
    let waiting = host.scene_frame(1).unwrap().indices.len();
    for _ in 0..wanted {
        host.text_input(44 * 20).fill(200);
        assert!(!host.supply_text((44, 5_000_000), (0, -18), 44.0));
        assert!(host.supply_text((44, 20), (0, -18), 44.0));
    }
    assert!(!host.supply_text((44, 20), (0, -18), 44.0));
    let flags = host.render_scenes(2.0);
    assert_eq!(
        flags,
        SceneFlags::READY | SceneFlags::BASE | SceneFlags::ATLAS
    );
    assert!(host.scene_frame(1).unwrap().indices.len() > waiting);
    assert_eq!(host.render_scenes(2.0), SceneFlags::READY);
}
