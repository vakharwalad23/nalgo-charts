//! Tests of the chart host: kept bodies, layers, mesh frames and input caps.

use nalgo_charts::chart::ChartType;
use nalgo_charts::compare::CompareChart;
use nalgo_charts::replay::ReplayChart;
use nalgo_charts::scale::ScaleMode;

use super::*;
use crate::Spot;

const OPEN: f64 = 1_792_122_300_000.0;

fn host_with_bars(n: usize) -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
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
    host
}

#[test]
fn a_loaded_chart_draws_candles_and_ticks_redraw() {
    let mut host = host_with_bars(300);
    assert!(host.render() > 300);
    assert!(!host.frame().text.is_empty());
    assert_ne!(
        host.tick(OPEN + 299.0 * 60_000.0 + 1_000.0, 24_900.0, 2.0)
            .0
            & Flags::REDRAW,
        0
    );
    assert_eq!(host.tick(f64::NAN, 1.0, 1.0).0, 0);
    assert_eq!(host.tick(1.0, f64::INFINITY, 1.0).0, 0);
}

#[test]
fn a_tick_says_when_it_opened_a_bar_also_behind_renko_and_a_replay() {
    let mut host = host_with_bars(300);
    let opened = |host: &mut ChartHost, minute: f64| {
        host.tick(OPEN + minute * 60_000.0, 24_900.0, 2.0).0 & Flags::BAR_OPENED != 0
    };
    assert!(!opened(&mut host, 299.5));
    assert!(opened(&mut host, 300.0));
    assert!(!opened(&mut host, 300.5));
    assert!(host.chart.start_replay(OPEN as i64 + 100 * 60_000));
    assert!(opened(&mut host, 301.0));
    assert!(!opened(&mut host, 301.5));
    assert!(host.chart.stop_replay());
    host.set_chart_type(8);
    assert!(opened(&mut host, 302.0));
    assert!(!opened(&mut host, 302.5));
}

#[test]
fn configure_reads_the_timeframe_and_keeps_size_theme_and_smoothing() {
    let mut host = host_with_bars(10);
    host.set_theme([0x0102_03ff; 8]);
    host.text_input(2).copy_from_slice(b"5m");
    host.set_smoothing(40.0);
    assert!(host.configure(300_000.0, 2));
    // Hosts turn smoothing on once, before they know the timeframe
    assert_eq!(host.chart.smoothing(), 40.0);
    assert_eq!(host.chart.size(), (800.0, 500.0));
    assert_eq!(host.chart.theme.bg, Rgba::rgb(1, 2, 3));
    assert!(!host.configure(0.0, 2));
    host.text_input(2).copy_from_slice(&[0xff, 0xfe]);
    assert!(!host.configure(60_000.0, 2));
    assert!(!host.configure(60_000.0, 9));
}

#[test]
fn input_reports_redraws_and_history_requests() {
    let mut host = host_with_bars(300);
    host.render();
    let moved = host.pointer(1, 1, 0, Spot::untimed(400.0, 200.0));
    assert_ne!(moved.0 & Flags::REDRAW, 0);
    let mut asked = false;
    for _ in 0..200 {
        let f = host.wheel(-400.0, 0.0, Spot::untimed(400.0, 200.0));
        asked |= f.0 & Flags::NEED_HISTORY != 0;
    }
    assert!(asked);
    host.text_input(4).copy_from_slice(b"KeyR");
    let reset = host.key(4, KeyMods(1), false);
    assert_ne!(reset.0 & Flags::REDRAW, 0);
}

#[test]
fn a_hover_redraws_only_the_overlay_and_matches_a_full_render() {
    let mut host = host_with_bars(300);
    host.render();
    for (k, x) in [120.0, 300.0, 520.0].into_iter().enumerate() {
        host.pointer(1, 1, 0, Spot::untimed(x, 200.0));
        if k == 1 {
            assert_ne!(
                host.tick(OPEN + 299.0 * 60_000.0 + 5_000.0, 24_950.0, 1.0)
                    .0
                    & Flags::REDRAW,
                0
            );
        }
        host.render();
        let mut full = FrameBuffer::default();
        host.chart.render(&mut full);
        assert_eq!(host.frame().words, full.words, "frame after move {k}");
        assert_eq!(host.frame().text, full.text, "text after move {k}");
    }
    let body = host.body.as_ref().map(|b| b.revision);
    host.pointer(1, 1, 0, Spot::untimed(200.0, 220.0));
    host.render();
    assert_eq!(host.body.as_ref().map(|b| b.revision), body);
    host.chart.settings.volume = false;
    host.render();
    let mut full = FrameBuffer::default();
    host.chart.render(&mut full);
    assert_eq!(host.frame().words, full.words);
    host.pointer(4, 1, 0, Spot::untimed(200.0, 220.0));
    host.render();
    let mut full = FrameBuffer::default();
    host.chart.render(&mut full);
    assert_eq!(host.frame().words, full.words);
}

#[test]
fn layers_keep_the_base_until_its_key_changes() {
    let mut host = host_with_bars(300);
    assert!(host.render_layers());
    let base = host.base.words.clone();
    let live = host.live.words.len();
    assert!(live * 10 < base.len());
    host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
    assert!(!host.render_layers());
    assert_ne!(
        host.tick(OPEN + 299.0 * 60_000.0 + 1_000.0, 24_799.0, 0.0)
            .0
            & Flags::REDRAW,
        0
    );
    assert!(
        !host.render_layers(),
        "a tick inside the pane keeps the base"
    );
    assert_eq!(host.base.words, base);
    host.wheel(-200.0, 0.0, Spot::untimed(300.0, 200.0));
    assert!(host.render_layers());
    host.text_input(2).copy_from_slice(b"5m");
    assert!(host.configure(300_000.0, 2));
    assert!(host.render_layers());
}

#[test]
fn layer_splits_part_each_layered_frame_where_its_second_layer_starts() {
    for mesh in [false, true] {
        let mut host = host_with_bars(300);
        host.set_mesh(mesh);
        host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
        assert!(host.render_layers());
        let frame = host.chart.frame();
        let alone = |layers: &[Layer]| {
            let mut f = FrameBuffer::default();
            f.set_mesh(mesh);
            for layer in layers {
                host.chart.render_with(&mut f, &frame, *layer);
            }
            f.finish();
            f.words
        };
        let base_split = host.layer_split(0);
        assert_eq!(host.base.words[..base_split], alone(&[Layer::Base])[..]);
        assert_eq!(
            host.live.words[..host.layer_split(1)],
            alone(&[Layer::Live])[..]
        );
        // The second parts reference vertices after the first, so only plain frames compare
        if !mesh {
            assert_eq!(host.base.words[base_split..], alone(&[Layer::Overlay])[..]);
            assert_eq!(
                host.live.words[host.layer_split(1)..],
                alone(&[Layer::Top, Layer::Pointer])[..]
            );
        }
        let mut i = 0;
        while i < base_split {
            i += op_len(&host.base.words, i);
        }
        assert_eq!(i, base_split, "the split falls on an op boundary");
        assert_eq!(host.layer_split(2), 0);
    }
}

#[test]
fn mesh_frames_hold_the_same_calls_and_keep_bodies() {
    let mut host = host_with_bars(300);
    host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
    let mut plain = FrameBuffer::default();
    host.chart.render(&mut plain);
    host.set_mesh(true);
    host.render();
    let (kept, quads) = split_mesh(&plain.words);
    let mesh = host.frame();
    assert_eq!(without_vertices(&mesh.words), kept);
    assert_eq!(mesh.vertex_count(), quads * 4);
    assert_eq!(mesh.index_count(), quads * 6);
    assert_eq!(mesh.vertices.len(), mesh.vertex_count() * 2);
    assert_eq!(mesh.text, plain.text);
    // A hover keeps the meshed body and equals a fresh mesh render
    for x in [120.0, 520.0] {
        host.pointer(1, 1, 0, Spot::untimed(x, 240.0));
        host.render();
        let mut full = FrameBuffer::default();
        full.set_mesh(true);
        host.chart.render(&mut full);
        full.finish();
        assert_eq!(host.frame().words, full.words);
        assert_eq!(host.frame().vertices, full.vertices);
        assert_eq!(host.frame().colors, full.colors);
        assert_eq!(host.frame().indices, full.indices);
    }
    assert!(host.render_layers());
    assert!(host.base.vertex_count() > host.live.vertex_count());
    assert!(host.output(2).is_some_and(|f| f.vertex_count() > 0));
    assert!(host.output(3).is_none());
    host.set_mesh(false);
    host.render();
    assert_eq!(host.frame().vertex_count(), 0);
    assert!(host.render_layers(), "switching mode draws the base again");
}

// Ops of a plain frame without the ones mesh mode turns into quads, and the quad count
fn split_mesh(words: &[u32]) -> (Vec<u32>, usize) {
    let (mut kept, mut quads, mut i) = (Vec::new(), 0, 0);
    while let Some(&op) = words.get(i) {
        let len = op_len(words, i);
        let meshed = match op {
            0 => true,
            1 => {
                let width = f32::from_bits(words[i + 2]);
                words[i + 3] == 0 && f64::from(width) <= crate::MESH_STROKE_MAX
            }
            _ => false,
        };
        if meshed {
            quads += if op == 0 {
                1
            } else {
                let n = words[i + 4] as usize;
                (0..n.saturating_sub(1))
                    .filter(|k| {
                        let p = i + 5 + 2 * k;
                        words[p..p + 2] != words[p + 2..p + 4]
                    })
                    .count()
            };
        } else {
            kept.extend_from_slice(&words[i..i + len]);
        }
        i += len;
    }
    (kept, quads)
}

fn without_vertices(words: &[u32]) -> Vec<u32> {
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(&op) = words.get(i) {
        let len = op_len(words, i);
        if op != 7 {
            out.extend_from_slice(&words[i..i + len]);
        }
        i += len;
    }
    out
}

fn op_len(words: &[u32], i: usize) -> usize {
    match words[i] {
        0 => 6,
        1 => 5 + 2 * words[i + 4] as usize,
        2 => 3 + 2 * words[i + 2] as usize,
        3 | 5 => 5,
        4 => 9,
        6 => 1,
        _ => 5,
    }
}

#[test]
fn the_scale_mode_reaches_the_chart_and_relabels_it() {
    let mut host = host_with_bars(300);
    for (code, mode) in [
        (1, ScaleMode::Log),
        (2, ScaleMode::Percent),
        (9, ScaleMode::Linear),
    ] {
        host.set_scale_mode(code);
        assert_eq!(host.chart.settings.scale, mode);
    }
    host.set_scale_mode(2);
    host.render();
    assert!(String::from_utf8_lossy(&host.frame().text).contains('%'));
}

#[test]
fn every_chart_type_reaches_the_chart_and_keeps_meshed_bodies() {
    let mut host = host_with_bars(300);
    host.set_mesh(true);
    for (code, kind) in [
        (1, ChartType::HollowCandles),
        (2, ChartType::Bars),
        (3, ChartType::HeikinAshi),
        (4, ChartType::Line),
        (5, ChartType::Area),
        (6, ChartType::Baseline),
        (7, ChartType::StepLine),
        (8, ChartType::Renko),
        (9, ChartType::Candles),
    ] {
        host.set_chart_type(code);
        assert_eq!(host.chart.settings.chart_type, kind);
        host.pointer(1, 1, 0, Spot::untimed(300.0, 200.0));
        host.render();
        host.pointer(1, 1, 0, Spot::untimed(420.0, 260.0));
        host.render();
        let mut full = FrameBuffer::default();
        full.set_mesh(true);
        host.chart.render(&mut full);
        full.finish();
        assert_eq!(host.frame().words, full.words, "{kind:?}");
        assert_eq!(host.frame().vertices, full.vertices, "{kind:?}");
        assert!(host.render_layers(), "{kind:?} draws the base again");
    }
}

#[test]
fn the_magnet_reaches_the_chart() {
    let mut host = host_with_bars(50);
    for (code, magnet) in [(1, Magnet::Weak), (2, Magnet::Strong), (7, Magnet::Off)] {
        host.set_magnet(code);
        assert_eq!(host.chart.settings.magnet, magnet);
    }
}

#[test]
fn the_clock_shows_the_countdown_once_a_second() {
    let mut host = host_with_bars(300);
    let last = OPEN + 299.0 * 60_000.0;
    assert!(host.set_now(last + 20_000.0));
    assert!(!host.set_now(last + 20_400.0));
    host.render();
    assert!(String::from_utf8_lossy(&host.frame().text).contains("00:40"));
    assert!(host.set_now(f64::NAN));
    assert!(!host.set_now(-5.0));
}

#[test]
fn pane_shares_cross_by_id_and_divider_drags_raise_flags() {
    let mut host = host_with_bars(200);
    host.text_input(3).copy_from_slice(b"rsi");
    assert!(host.pane_share(3).is_nan());
    assert!(host.set_pane_share(3, 0.25));
    host.text_input(3).copy_from_slice(b"rsi");
    assert_eq!(host.pane_share(3), 0.25);
    host.text_input(3).copy_from_slice(b"rsi");
    assert!(host.set_pane_share(3, f64::NAN));
    host.text_input(3).copy_from_slice(b"rsi");
    assert!(host.pane_share(3).is_nan());
    host.text_input(2).copy_from_slice(&[0xff, 0xfe]);
    assert!(!host.set_pane_share(2, 0.3));
    let text = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");
    assert!(host.chart.set_indicator("rsi", text, "").is_ok());
    let divider = host.chart.layout().panes[0].1.y;
    host.pointer(1, 1, 0, Spot::untimed(300.0, divider));
    assert_eq!(host.cursor(), 1);
    host.pointer(0, 1, 0, Spot::untimed(300.0, divider));
    assert_eq!(host.cursor(), 1);
    host.pointer(1, 1, 0, Spot::untimed(300.0, divider - 40.0));
    let up = host.pointer(2, 1, 0, Spot::untimed(300.0, divider - 40.0));
    assert_ne!(up.0 & Flags::PANES_CHANGED, 0);
    host.text_input(3).copy_from_slice(b"rsi");
    assert!(host.pane_share(3) > 0.0);
}

#[test]
fn inputs_are_capped_and_short_rows_dropped() {
    let mut host = ChartHost::new();
    assert_eq!(host.numbers(usize::MAX).len(), MAX_BARS * BAR_FIELDS);
    assert_eq!(host.text_input(MAX_TEXT + 1_000).len(), MAX_TEXT);
    host.numbers(BAR_FIELDS + 2);
    host.load(5, false);
    assert_eq!(host.chart.bars().len(), 1);
}

#[test]
fn a_tool_picked_by_name_places_a_drawing_and_unknown_names_stop_drawing() {
    let mut host = host_with_bars(300);
    let name = b"longPosition";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    for (x, y) in [(300.0, 200.0), (450.0, 150.0)] {
        host.pointer(0, 1, 0, Spot::untimed(x, y));
        host.pointer(2, 1, 0, Spot::untimed(x, y));
    }
    assert_eq!(host.chart.drawings().len(), 1);
    assert_eq!(host.chart.drawings()[0].points.len(), 3);
    let name = b"segment";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    let name = b"spline";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(!host.set_tool(name.len()));
    assert_eq!(host.chart.tool(), None);
    assert!(!host.set_tool(0));
}

#[test]
fn the_brush_picked_by_name_draws_a_stroke() {
    let mut host = host_with_bars(300);
    let name = b"brush";
    host.text_input(name.len()).copy_from_slice(name);
    assert!(host.set_tool(name.len()));
    host.pointer(0, 1, 0, Spot::untimed(200.0, 200.0));
    for i in 1..40 {
        host.pointer(
            1,
            1,
            0,
            Spot::untimed(200.0 + f64::from(i) * 5.0, 200.0 + f64::from(i % 7) * 4.0),
        );
    }
    host.pointer(2, 1, 0, Spot::untimed(395.0, 224.0));
    let drawings = host.chart.drawings();
    assert_eq!(drawings.len(), 1);
    assert!(drawings[0].points.len() > 2);
}

#[test]
fn compares_cross_with_their_id_label_and_bars() {
    let mut host = host_with_bars(100);
    let input = host.numbers(50 * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let close = 51_000.0 + i as f64;
        bar.copy_from_slice(&[OPEN + i as f64 * 60_000.0, close, close, close, close, 1.0]);
    }
    let text = b"bank\tOTHERCOIN";
    host.text_input(text.len()).copy_from_slice(text);
    assert!(host.set_compare(text.len(), 50, 0x2878dcff));
    let series = &host.chart.compares()[0];
    assert_eq!(
        (series.id.as_str(), series.label.as_str()),
        ("bank", "OTHERCOIN")
    );
    assert_eq!(series.points().len(), 50);
    assert_eq!(series.color, Rgba::rgb(0x28, 0x78, 0xdc));
    host.text_input(4).copy_from_slice(b"bank");
    assert!(host.compare_tick(4, OPEN + 49.0 * 60_000.0 + 1_000.0, 51_100.0));
    assert_eq!(host.chart.compares()[0].points()[49].1, 51_100.0);
    host.text_input(4).copy_from_slice(b"bank");
    assert!(!host.compare_tick(4, f64::NAN, 51_100.0));
    host.text_input(4).copy_from_slice(b"bank");
    assert!(host.remove_compare(4));
    assert!(host.chart.compares().is_empty());
    host.text_input(4).copy_from_slice(b"bank");
    assert!(!host.set_compare(4, 50, 0));
}

#[test]
fn the_volume_profile_rows_reach_the_chart() {
    let mut host = host_with_bars(100);
    for (rows, expected) in [(24, 24), (2, 4), (70_000, 200), (0, 0)] {
        host.set_volume_profile(rows);
        assert_eq!(
            nalgo_charts::volume_profile::VolumeProfileChart::volume_profile(&host.chart),
            expected
        );
    }
}

#[test]
fn replay_runs_through_the_host_and_pick_raises_its_flag() {
    let mut host = host_with_bars(300);
    assert_eq!(host.replay_shown(), 0);
    assert!(host.start_replay(OPEN + 99.0 * 60_000.0));
    assert_eq!(host.replay_shown(), 100);
    assert!(host.replay_step());
    assert_eq!(host.replay_shown(), 101);
    assert!(host.replay_back());
    assert!(host.stop_replay());
    assert!(!host.stop_replay());
    assert!(!host.start_replay(f64::NAN));
    host.set_replay_pick(true);
    let flags = host.pointer(0, 1, 0, Spot::untimed(400.0, 200.0));
    assert_ne!(flags.0 & Flags::REPLAY_CHANGED, 0);
    assert!(host.replay_shown() > 0);
}

#[test]
fn drawing_history_runs_through_the_host() {
    let mut host = host_with_bars(300);
    assert!(!host.undo());
    assert!(!host.copy_drawing());
    let name = b"segment";
    host.text_input(name.len()).copy_from_slice(name);
    host.set_tool(name.len());
    for (x, y) in [(200.0, 200.0), (400.0, 150.0)] {
        host.pointer(0, 1, 0, Spot::untimed(x, y));
        host.pointer(2, 1, 0, Spot::untimed(x, y));
    }
    assert!(host.copy_drawing());
    assert!(host.paste_drawing());
    assert_eq!(host.chart.drawings().len(), 2);
    assert!(host.undo());
    assert_eq!(host.chart.drawings().len(), 1);
    assert!(host.redo());
    assert!(!host.redo());
}
