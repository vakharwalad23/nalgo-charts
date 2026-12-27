//! Films a live chart under a simulated tick stream at 60 frames a second, with smoothing off
//! or on, as raw RGB frames on stdout for ffmpeg. The frames are the chart's scene triangles
//! rasterised on the CPU by pixel centers with no antialiasing, as Flutter's vertex path draws
//! them, so a film shows what the Flutter scene painter shows.
//!
//! `cargo run --release -p nalgo-charts-scene --example smooth_film -- <smooth ms> <seconds>`
//! `| ffmpeg -f rawvideo -pix_fmt rgb24 -s 780x1280 -r 60 -i - film.mp4`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::io::Write;

use nalgo_charts_core::Chart;
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::Layer;
use nalgo_charts_scene::{Atlas, Scene};

mod raster;

use raster::raster;

const W: f64 = 390.0;
const H: f64 = 640.0;
const SCALE: f64 = 2.0;
const MIN: i64 = 60_000;
const FPS: f64 = 60.0;
const T0: i64 = 1_792_122_300_000;
const LAYERS: [Layer; 5] = [
    Layer::Base,
    Layer::Live,
    Layer::Overlay,
    Layer::Top,
    Layer::Pointer,
];

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn history(rng: &mut Lcg, n: usize) -> Vec<Bar> {
    let mut close = 24_480.0;
    (0..n)
        .map(|i| {
            let open = close;
            close += (rng.next() - 0.5) * 14.0;
            let (hi, lo) = (open.max(close), open.min(close));
            Bar {
                time: T0 + i as i64 * MIN,
                open,
                high: hi + rng.next() * 5.0,
                low: lo - rng.next() * 5.0,
                close,
                volume: 2_000.0 + rng.next() * 3_000.0,
            }
        })
        .collect()
}

// Ticks as (ms into the film, price): gaps of 80 ms to 900 ms, a steady climb from 4 s to 6 s
// that steps the price scale, and steps of a few points as an index trades
fn ticks(rng: &mut Lcg, start: f64, seconds: f64) -> Vec<(f64, f64)> {
    let (mut t, mut p, mut out) = (0.0, start, Vec::new());
    while t < seconds * 1000.0 {
        t += 80.0 + rng.next() * 820.0;
        let drift = if (4_000.0..6_000.0).contains(&t) {
            2.2
        } else {
            0.0
        };
        p += (rng.next() - 0.5) * 4.0 + drift;
        out.push((t, (p * 20.0).round() / 20.0));
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let smooth: f64 = args.get(1).map_or(0.0, |a| a.parse().unwrap());
    let seconds: f64 = args.get(2).map_or(14.0, |a| a.parse().unwrap());
    let mut rng = Lcg(20_261_214);
    let bars = history(&mut rng, 120);
    // The film starts 50 s into the forming bar, so a new bar opens 10 s in
    let forming = bars.last().unwrap().time;
    let start_ms = forming + 50_000;
    let stream = ticks(&mut rng, bars.last().unwrap().close, seconds);
    let mut c = Chart::new("1m", MIN);
    c.resize(W, H);
    c.load(bars, true);
    c.set_smoothing(smooth);
    let mut atlas = Atlas::new().unwrap();
    let mut scenes: Vec<Scene> = LAYERS.iter().map(|_| Scene::default()).collect();
    let (w, h) = ((W * SCALE) as usize, (H * SCALE) as usize);
    let mut px = vec![0.0f32; w * h * 3];
    let mut bytes = vec![0u8; w * h * 3];
    let mut out = std::io::stdout().lock();
    let mut next = 0;
    let frames = (seconds * FPS) as usize;
    let mut build_us = 0u128;
    for f in 0..frames {
        let now = f as f64 * 1000.0 / FPS;
        while let Some(&(t, p)) = stream.get(next).filter(|(t, _)| *t <= now) {
            c.tick(start_ms + t as i64, p, 1.0);
            next += 1;
        }
        let built = std::time::Instant::now();
        c.advance(now);
        let mut frame = c.frame();
        for (scene, layer) in scenes.iter_mut().zip(LAYERS) {
            scene.begin(W, H, SCALE);
            c.render_with(&mut scene.painter(&mut atlas), &mut frame, layer);
        }
        build_us += built.elapsed().as_micros();
        px.fill(0.0);
        for scene in &scenes {
            raster(scene, atlas.texels(), &mut px, w);
        }
        for (b, v) in bytes.iter_mut().zip(&px) {
            *b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        out.write_all(&bytes).unwrap();
    }
    eprintln!(
        "smooth {smooth} ms: {frames} frames, {} ticks, {:.1} us engine work a frame",
        stream.len(),
        build_us as f64 / frames as f64
    );
}
