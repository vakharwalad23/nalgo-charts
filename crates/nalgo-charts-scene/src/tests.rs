use nalgo_charts_core::Chart;
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::Layer;
use nalgo_charts_core::paint::{
    Align, Baseline, Dash, Painter, Point, Rect, Rgba, Stroke, TextStyle,
};

use crate::{ATLAS_SIZE, Atlas, Picture, Scene, Vertex};

const RED: Rgba = Rgba::rgb(255, 0, 0);

fn scene(w: f64, h: f64, scale: f64) -> (Scene, Atlas) {
    let mut s = Scene::default();
    s.begin(w, h, scale);
    (s, Atlas::new().unwrap())
}

// Pixel-center coverage of the scene's solid triangles, honouring each batch's scissor
fn raster(s: &Scene) -> Vec<u32> {
    let (w, h) = s.device_size();
    let scale = s.scale() as f32;
    let mut out = vec![0u32; (w * h) as usize];
    for b in &s.batches {
        let tris = &s.indices[b.first as usize..(b.first + b.count) as usize];
        for t in tris.chunks(3) {
            let v: Vec<Vertex> = t.iter().map(|i| s.vertices[*i as usize]).collect();
            let p: Vec<(f32, f32)> = v.iter().map(|v| (v.x * scale, v.y * scale)).collect();
            for y in b.clip.y..b.clip.y + b.clip.height {
                for x in b.clip.x..b.clip.x + b.clip.width {
                    let c = (x as f32 + 0.5, y as f32 + 0.5);
                    if inside(&p, c) {
                        out[(y * w + x) as usize] = v[0].color;
                    }
                }
            }
        }
    }
    out
}

fn inside(p: &[(f32, f32)], c: (f32, f32)) -> bool {
    let e = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (d0, d1, d2) = (e(p[0], p[1]), e(p[1], p[2]), e(p[2], p[0]));
    (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
}

fn red() -> u32 {
    u32::from_le_bytes([255, 0, 0, 255])
}

#[test]
fn a_rect_covers_exactly_its_device_pixels() {
    let (mut s, mut a) = scene(10.0, 10.0, 2.0);
    s.painter(&mut a)
        .fill_rect(Rect::new(1.0, 2.0, 3.0, 4.0), RED);
    assert_eq!(
        (s.vertices.len(), s.indices.len(), s.batches.len()),
        (4, 6, 1)
    );
    let px = raster(&s);
    let lit = px.iter().filter(|c| **c == red()).count();
    assert_eq!(lit, 6 * 8);
    assert_eq!(px[(4 * 20 + 2) as usize], red());
    assert_eq!(px[(3 * 20 + 2) as usize], 0);
}

#[test]
fn clips_nest_and_cut_batches_only_when_they_change() {
    let (mut s, mut a) = scene(100.0, 50.0, 1.0);
    let mut p = s.painter(&mut a);
    p.fill_rect(Rect::new(0.0, 0.0, 10.0, 10.0), RED);
    p.fill_rect(Rect::new(20.0, 0.0, 10.0, 10.0), RED);
    p.clip(Rect::new(0.0, 0.0, 50.0, 50.0));
    p.clip(Rect::new(25.0, 0.0, 100.0, 5.0));
    p.fill_rect(Rect::new(0.0, 0.0, 100.0, 50.0), RED);
    p.unclip();
    p.fill_rect(Rect::new(0.0, 0.0, 100.0, 50.0), RED);
    p.unclip();
    assert_eq!(s.batches.len(), 3);
    assert_eq!(s.batches[0].count, 12);
    let c = s.batches[1].clip;
    assert_eq!((c.x, c.y, c.width, c.height), (25, 0, 25, 5));
    assert_eq!(s.batches[2].clip.width, 50);
}

#[test]
fn an_empty_clip_draws_nothing() {
    let (mut s, mut a) = scene(100.0, 50.0, 1.0);
    let mut p = s.painter(&mut a);
    p.clip(Rect::new(200.0, 0.0, 10.0, 10.0));
    p.fill_rect(Rect::new(0.0, 0.0, 100.0, 50.0), RED);
    p.unclip();
    assert!(s.vertices.is_empty() && s.batches.is_empty());
}

#[test]
fn a_hairline_still_covers_a_device_pixel() {
    let (mut s, mut a) = scene(20.0, 20.0, 1.0);
    let thin = Stroke {
        color: RED,
        width: 0.25,
        dash: Dash::Solid,
    };
    s.painter(&mut a)
        .stroke_path(&[Point::new(0.0, 10.5), Point::new(20.0, 10.5)], thin);
    let lit = raster(&s).iter().filter(|c| **c == red()).count();
    assert_eq!(lit, 20);
}

#[test]
fn dashes_follow_the_pattern_across_bends() {
    let (mut s, mut a) = scene(100.0, 100.0, 1.0);
    let dashed = Stroke {
        color: RED,
        width: 1.0,
        dash: Dash::Dashed,
    };
    // 6 on, 4 off: 20 px make two dashes; the bend at 13 sits inside the second dash
    let pts = [
        Point::new(0.0, 0.5),
        Point::new(13.0, 0.5),
        Point::new(13.0, 7.5),
    ];
    s.painter(&mut a).stroke_path(&pts, dashed);
    assert_eq!(s.vertices.len() / 4, 3);
    let lengths: Vec<f32> = s
        .vertices
        .chunks(4)
        .map(|q| ((q[1].x - q[0].x).powi(2) + (q[1].y - q[0].y).powi(2)).sqrt())
        .collect();
    assert_eq!(lengths, vec![6.0, 3.0, 3.0]);
}

#[test]
fn wide_strokes_get_round_joins_and_thin_ones_do_not() {
    let pts = [
        Point::new(0.0, 0.0),
        Point::new(10.0, 10.0),
        Point::new(20.0, 0.0),
    ];
    for (width, quads_only) in [(1.0, true), (3.0, false)] {
        let (mut s, mut a) = scene(30.0, 30.0, 1.0);
        let st = Stroke {
            color: RED,
            width,
            dash: Dash::Solid,
        };
        s.painter(&mut a).stroke_path(&pts, st);
        assert_eq!(s.vertices.len() == 8, quads_only);
    }
}

#[test]
fn concave_and_crossing_fills_cover_the_non_zero_area() {
    let (mut s, mut a) = scene(20.0, 20.0, 1.0);
    // A bow tie: two triangles meeting at the center, as a band whose lines cross
    let bow = [
        Point::new(0.0, 0.0),
        Point::new(20.0, 20.0),
        Point::new(20.0, 0.0),
        Point::new(0.0, 20.0),
    ];
    s.painter(&mut a).fill_path(&bow, RED);
    let px = raster(&s);
    assert_eq!(px[(10 * 20 + 2) as usize], red());
    assert_eq!(px[(10 * 20 + 17) as usize], red());
    assert_eq!(px[(2 * 20 + 10) as usize], 0);
    assert_eq!(px[(17 * 20 + 10) as usize], 0);
}

#[test]
fn a_stroke_with_no_length_leaves_no_batch_behind_a_seal() {
    let (mut s, mut a) = scene(20.0, 20.0, 1.0);
    let dot = [Point::new(3.0, 3.0); 3];
    let square = Rect::new(0.0, 0.0, 5.0, 5.0);
    s.painter(&mut a).fill_rect(square, RED);
    assert_eq!(s.seal(), 1);
    s.painter(&mut a).stroke_path(&dot, Stroke::solid(RED, 1.0));
    assert_eq!(s.batches.len(), 1);
    s.painter(&mut a).fill_rect(square, RED);
    assert_eq!((s.batches.len(), s.batches[0].count), (2, 6));
}

#[test]
fn degenerate_shapes_are_skipped() {
    let (mut s, mut a) = scene(20.0, 20.0, 1.0);
    let mut p = s.painter(&mut a);
    p.fill_path(&[Point::new(f64::NAN, 0.0), Point::new(1.0, 1.0)], RED);
    p.fill_path(
        &[
            Point::new(0.0, 0.0),
            Point::new(5.0, 5.0),
            Point::new(10.0, 10.0),
        ],
        RED,
    );
    p.fill_rect(Rect::new(0.0, 0.0, 0.0, 5.0), RED);
    p.fill_circle(Point::new(5.0, 5.0), 0.0, RED);
    p.fill_rect(Rect::new(0.0, 0.0, 5.0, 5.0), Rgba { a: 0, ..RED });
    assert!(raster(&s).iter().all(|c| *c == 0));
}

#[test]
fn text_lands_on_the_texel_grid_and_reuses_glyphs() {
    let (mut s, mut a) = scene(200.0, 40.0, 2.0);
    let style = TextStyle {
        color: RED,
        size: 11.0,
        align: Align::Right,
        baseline: Baseline::Middle,
    };
    a.take_dirty();
    s.painter(&mut a)
        .text("12 34.50", Point::new(150.3, 20.0), style);
    let dirty = a.take_dirty();
    assert!(dirty.is_some());
    // Seven glyphs with ink; the space takes only an advance
    assert_eq!(s.vertices.len(), 7 * 4);
    for v in &s.vertices {
        assert_eq!((v.x * 2.0).fract(), 0.0, "x {}", v.x);
        assert_eq!((v.y * 2.0).fract(), 0.0, "y {}", v.y);
    }
    let right = s.vertices.iter().map(|v| v.x).fold(0.0, f32::max);
    assert!((right - 150.3).abs() < 1.5, "right edge {right}");
    s.painter(&mut a)
        .text("43.21", Point::new(10.0, 10.0), style);
    assert_eq!(a.take_dirty(), None);
}

#[test]
fn ten_digits_take_ten_tabular_advances() {
    let mut a = Atlas::new().unwrap();
    let run = a.layout("1234567890", 10.0, 1.0);
    assert!((run.width - 47.4).abs() < 0.5, "width {}", run.width);
}

#[test]
fn trim_starts_a_crowded_atlas_afresh() {
    let mut a = Atlas::new().unwrap();
    let before = a.generation();
    a.trim();
    assert_eq!(a.generation(), before);
    let mut size = 8.0;
    while a.generation() == before && size < 400.0 {
        a.layout("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ", size, 1.0);
        size += 1.0;
        a.trim();
    }
    assert!(a.generation() > before);
    assert_eq!(a.texels().len(), (ATLAS_SIZE * ATLAS_SIZE) as usize);
}

#[test]
fn every_printable_ascii_glyph_but_space_has_ink() {
    let mut atlas = Atlas::new().unwrap();
    let all: String = (' '..='~').collect();
    for (size, scale) in [(10.0, 1.0), (11.0, 2.0), (13.0, 3.0)] {
        let run = atlas.layout(&all, size, scale);
        assert_eq!(run.glyphs.len(), all.len() - 1, "size {size} at {scale}x");
        assert!(run.glyphs.iter().all(|g| g.width > 0.0 && g.height > 0.0));
    }
}

#[test]
fn currency_signs_a_unit_may_carry_have_ink() {
    let mut atlas = Atlas::new().unwrap();
    let signs = "\u{20b9}\u{20ac}\u{a3}\u{a5}\u{20bd}\u{20aa}\u{20b1}\u{a2}";
    let run = atlas.layout(signs, 11.0, 2.0);
    assert_eq!(run.glyphs.len(), signs.chars().count());
    assert!(run.glyphs.iter().all(|g| g.width > 0.0 && g.height > 0.0));
}

#[test]
fn line_metrics_come_from_the_face_at_the_em_size() {
    let mut atlas = Atlas::new().unwrap();
    // The face's hhea line is 1.24 em tall with its baseline 0.925 em down
    let run = atlas.layout("0", 11.0, 2.0);
    assert!((run.height - 13.64).abs() < 1e-3, "{}", run.height);
    assert!((run.ascent - 10.175).abs() < 1e-3, "{}", run.ascent);
    // Digits share one width, so a price holds still while it ticks
    let a = atlas.layout("111", 11.0, 2.0).width;
    let b = atlas.layout("888", 11.0, 2.0).width;
    assert!((a - b).abs() < 1e-9 && a > 0.0);
}

#[test]
fn a_face_without_truetype_tables_is_refused() {
    assert!(crate::face::Face::new(b"not a font").is_err());
}

fn chart() -> Chart {
    let mut c = Chart::new("1m", 60_000);
    let bars = (0..300)
        .map(|i| {
            let p = 100.0 + (i as f64 * 0.3).sin() * 5.0;
            Bar {
                time: 1_700_000_000_000 + i * 60_000,
                open: p,
                high: p + 1.0,
                low: p - 1.0,
                close: p + 0.5,
                volume: 10.0 + i as f64,
            }
        })
        .collect();
    c.load(bars, true);
    c.resize(800.0, 400.0);
    c
}

#[test]
fn a_whole_chart_becomes_one_batch_per_clip_inside_the_target() {
    let c = chart();
    let (mut s, mut a) = scene(800.0, 400.0, 2.0);
    c.render(&mut s.painter(&mut a));
    assert!(s.vertices.len() > 1000);
    assert!(s.batches.len() < 40, "batches {}", s.batches.len());
    let (w, h) = s.device_size();
    let mut end = 0;
    for b in &s.batches {
        assert_eq!(b.first, end);
        end += b.count;
        assert!(b.clip.x + b.clip.width <= w && b.clip.y + b.clip.height <= h);
    }
    assert_eq!(end as usize, s.indices.len());
    assert!(s.indices.iter().all(|i| (*i as usize) < s.vertices.len()));
    // Every layer of a layered frame builds on its own, as the host draws them apart
    for layer in [
        Layer::Base,
        Layer::Live,
        Layer::Overlay,
        Layer::Top,
        Layer::Pointer,
    ] {
        s.begin(800.0, 400.0, 2.0);
        c.render_layer(&mut s.painter(&mut a), layer);
        assert!(s.indices.len() % 3 == 0);
    }
}

#[test]
fn rebuilding_a_scene_reuses_its_buffers() {
    let c = chart();
    let (mut s, mut a) = scene(800.0, 400.0, 1.0);
    c.render(&mut s.painter(&mut a));
    let (cap, n) = (s.vertices.capacity(), s.vertices.len());
    s.begin(800.0, 400.0, 1.0);
    c.render(&mut s.painter(&mut a));
    assert_eq!((s.vertices.capacity(), s.vertices.len()), (cap, n));
}

#[test]
fn a_seal_starts_a_new_batch_under_the_same_clip() {
    let (mut s, mut a) = scene(100.0, 50.0, 1.0);
    s.painter(&mut a)
        .fill_rect(Rect::new(0.0, 0.0, 10.0, 10.0), RED);
    assert_eq!(s.seal(), 1);
    s.painter(&mut a)
        .fill_rect(Rect::new(0.0, 0.0, 10.0, 10.0), RED);
    assert_eq!(s.batches.len(), 2);
    assert_eq!((s.batches[1].first, s.batches[1].base), (6, 4));
}

#[test]
fn no_batch_spans_more_vertices_than_sixteen_bit_indices_reach() {
    let (mut s, mut a) = scene(100.0, 50.0, 1.0);
    let mut p = s.painter(&mut a);
    for i in 0..20_000 {
        p.fill_rect(Rect::new(f64::from(i % 90), 0.0, 1.0, 1.0), RED);
    }
    assert_eq!(s.batches.len(), 2);
    for b in &s.batches {
        let ix = &s.indices[b.first as usize..(b.first + b.count) as usize];
        assert!(
            ix.iter()
                .all(|i| *i >= b.base && ((*i - b.base) as usize) < crate::BATCH_VERTICES)
        );
    }
}

// Covered share of each device row of one column, from the alpha of the soft rectangle's quads
fn column_cover(s: &Scene, x: u32) -> Vec<f64> {
    let (w, h) = s.device_size();
    let px = raster(s);
    (0..h)
        .map(|y| f64::from(px[(y * w + x) as usize] >> 24) / 255.0)
        .collect()
}

#[test]
fn a_soft_rect_covers_cut_rows_by_their_share_and_moves_by_fractions() {
    let (mut s, mut a) = scene(10.0, 10.0, 2.0);
    s.painter(&mut a)
        .fill_rect_soft(Rect::new(1.0, 1.15, 3.0, 1.65), RED);
    let cover = column_cover(&s, 3);
    let total: f64 = cover.iter().sum();
    assert!((total - 3.3).abs() < 0.02, "{cover:?}");
    assert!((cover[2] - 0.7).abs() < 0.01 && cover[3] == 1.0 && (cover[5] - 0.6).abs() < 0.01);
    // Inside one device row the rectangle still shows its share
    let (mut s, mut a) = scene(10.0, 10.0, 1.0);
    s.painter(&mut a)
        .fill_rect_soft(Rect::new(1.0, 4.2, 3.0, 0.5), RED);
    let cover = column_cover(&s, 2);
    assert!((cover[4] - 0.5).abs() < 0.01 && cover.iter().sum::<f64>() < 0.51);
    // Its weighted middle follows a sub-pixel move instead of jumping a whole row
    let mut last = 0.0;
    for k in 0..10 {
        let (mut s, mut a) = scene(10.0, 10.0, 1.0);
        s.painter(&mut a)
            .fill_rect_soft(Rect::new(1.0, 3.0 + f64::from(k) * 0.1, 3.0, 2.0), RED);
        let cover = column_cover(&s, 2);
        let mid: f64 = cover
            .iter()
            .enumerate()
            .map(|(y, c)| (y as f64 + 0.5) * c)
            .sum::<f64>()
            / cover.iter().sum::<f64>();
        assert!(mid > last, "{k}: {mid} after {last}");
        last = mid;
    }
}

#[test]
fn every_glyph_keeps_its_shape_and_place() {
    let mut atlas = Atlas::new().unwrap();
    let all: String = (' '..='~').collect();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut take = |b: u8| hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    for (size, scale) in [(9.0, 1.0), (11.0, 2.0), (12.0, 2.75), (40.0, 3.0)] {
        for g in atlas.layout(&all, size, scale).glyphs {
            let place = [g.x, g.y, g.width, g.height, g.u, g.v];
            for v in place {
                (v as f32).to_le_bytes().into_iter().for_each(&mut take);
            }
        }
    }
    let rows = atlas.used_rows() * ATLAS_SIZE;
    atlas
        .texels()
        .iter()
        .take(rows as usize)
        .copied()
        .for_each(&mut take);
    assert_eq!(hash, 10_833_962_268_853_533_728);
}

#[test]
fn a_rounded_rectangle_is_a_fan_inside_its_box() {
    let (mut scene, mut atlas) = scene(100.0, 100.0, 1.0);
    let rect = Rect::new(10.0, 20.0, 40.0, 18.0);
    let red = Rgba::rgb(255, 0, 0);
    scene.painter(&mut atlas).fill_round_rect(rect, 3.0, red);
    assert_eq!((scene.vertices.len(), scene.indices.len()), (16, 42));
    let area: f64 = scene
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| scene.vertices[i as usize]);
            f64::from((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() / 2.0
        })
        .sum();
    // The box less its four corners: r squared times 4 less pi, a little more for flat arcs
    let cut = 40.0 * 18.0 - area;
    assert!((7.0..10.0).contains(&cut), "{cut}");
    for v in &scene.vertices {
        assert!((10.0..=50.0).contains(&v.x) && (20.0..=38.0).contains(&v.y));
    }
}

#[test]
fn a_fade_loses_its_alpha_evenly_down_to_the_floor() {
    let (mut scene, mut atlas) = scene(100.0, 100.0, 1.0);
    let line = [
        Point::new(0.0, 0.0),
        Point::new(10.0, 50.0),
        Point::new(10.0, 60.0),
        Point::new(20.0, 90.0),
    ];
    let c = Rgba::rgb(1, 2, 3).with_alpha(0.5);
    scene.painter(&mut atlas).fill_fade(&line, 0.0, 100.0, c);
    // The upright step has no area
    assert_eq!(scene.vertices.len(), 8);
    let alpha = |i: usize| scene.vertices[i].color.to_le_bytes()[3];
    assert_eq!([alpha(0), alpha(1), alpha(2), alpha(3)], [128, 64, 0, 0]);
    assert_eq!(alpha(5), 13);
}

#[test]
fn a_word_the_face_cannot_write_is_asked_for_once_and_drawn_from_its_picture() {
    let mut a = Atlas::new().unwrap();
    let text = "5 \u{76ee}\u{6a19} 24,510";
    let before = a.layout(text, 11.0, 2.0);
    a.layout(text, 11.0, 2.0);
    assert_eq!(a.wanted().len(), 1);
    assert_eq!(a.wanted()[0].text, "\u{76ee}\u{6a19}");
    assert_eq!(a.wanted()[0].px(), 22.0);
    a.take_dirty();
    let alpha = [255_u8; 40 * 20];
    let picture = Picture {
        width: 40,
        height: 20,
        left: 1,
        top: -18,
        advance: 60.0,
        alpha: &alpha,
    };
    assert!(!a.supply(&Picture {
        height: 21,
        ..picture
    }));
    assert!(a.supply(&picture));
    assert!(a.wanted().is_empty() && a.take_dirty().is_some());
    assert!(!a.supply(&picture), "nothing is wanted");
    let run = a.layout(text, 11.0, 2.0);
    assert!(a.wanted().is_empty());
    assert_eq!(run.glyphs.len(), before.glyphs.len() + 1);
    let word = run.glyphs[1];
    assert_eq!((word.width, word.height, word.y), (20.0, 10.0, -9.0));
    let texel = (word.v as usize) * ATLAS_SIZE as usize + word.u as usize;
    assert_eq!(a.texels()[texel], 255);
    // The figures after it start where the word leaves the pen
    let plain = |t: &str, a: &mut Atlas| a.layout(t, 11.0, 2.0).width;
    let around = plain("5 ", &mut a) + plain(" 24,510", &mut a);
    assert!((run.width - around - 30.0).abs() < 1e-9);
}

#[test]
fn number_formats_of_any_region_stay_in_the_face() {
    let mut a = Atlas::new().unwrap();
    a.layout("\u{2212}1\u{202f}234\u{2019}567,50\u{a0}%", 11.0, 2.0);
    assert!(a.wanted().is_empty());
}
