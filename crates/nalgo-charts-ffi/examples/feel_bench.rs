//! Measures how a chart moves rather than how fast it draws: scripted drags, flicks and zooms at
//! 60 frames a second, read back from the scene a client would paint. `cargo run --release -p
//! nalgo-charts-ffi --example feel_bench`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use nalgo_charts_ffi::{ChartHost, MOVING, Spot};

const MIN: f64 = 60_000.0;
const OPEN: f64 = 1_792_122_300_000.0;
const FRAME: f64 = 1_000.0 / 60.0;
const BARS: usize = 4_000;
const BAR_FIELDS: usize = 6;
const W: f64 = 1_280.0;
const H: f64 = 680.0;
// Alpha is the top byte of a scene color; a translucent mark is not a candle
const OPAQUE: u32 = 0xff;
const UP: u32 = 0x26a2_69ff;
const DOWN: u32 = 0xe548_4dff;
// The legend writes the bar's change in the candle colors above this height
const LEGEND: f64 = 24.0;
// The rounded ends of the last price tag are as narrow as a body, and stand still on the axis
const AXIS: f64 = 72.0;
const MOUSE: u32 = 0;
const TOUCH: u32 = 1;
const PRESS: u32 = 0;
const MOVE: u32 = 1;
const RELEASE: u32 = 2;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn point(host: &mut ChartHost, kind: u32, device: u32, x: f64, y: f64, at_ms: f64) {
    host.pointer(kind, 1, device, Spot { x, y, at_ms });
}

fn wheel(host: &mut ChartHost, dx: f64, dy: f64, at_ms: f64) {
    let (x, y) = (W / 2.0, H / 2.0);
    host.wheel(dx, dy, Spot { x, y, at_ms });
}

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(W, H);
    host.set_theme([
        0x0b0e_14ff,
        0x1c22_2cff,
        0xd7dc_e4ff,
        0x7d87_96ff,
        UP,
        DOWN,
        0x3fa9_f5ff,
        0xc9a2_27ff,
    ]);
    host.set_smoothing(40.0);
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut close = 24_500.0;
    let input = host.numbers(BARS * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let open = close;
        close = open + (rng.next() - 0.5) * 20.0;
        let (top, low) = (open.max(close), open.min(close));
        bar.copy_from_slice(&[
            OPEN + i as f64 * MIN,
            open,
            top + rng.next() * 6.0,
            low - rng.next() * 6.0,
            close,
            1_000.0,
        ]);
    }
    host.load(BARS, false);
    host
}

/// Left, width and top in device pixels of every candle body painted, left to right.
fn bodies(host: &mut ChartHost, ratio: f64) -> Vec<[f64; 3]> {
    host.render_scenes(ratio);
    let ink = |rgba: u32| (rgba >> 8) & 0x00ff_ffff;
    let mut out = Vec::new();
    for which in [0, 1] {
        let f = host.scene_frame(which).unwrap();
        let quads = f.colors.as_chunks::<4>().0.iter();
        for (c, p) in quads.zip(f.positions.as_chunks::<8>().0) {
            let rgb = c[0] & 0x00ff_ffff;
            if c[0] >> 24 != OPAQUE || (rgb != ink(UP) && rgb != ink(DOWN)) {
                continue;
            }
            let xs = [p[0], p[2], p[4], p[6]].map(|v| f64::from(v) * ratio);
            let ys = [p[1], p[3], p[5], p[7]].map(|v| f64::from(v) * ratio);
            let left = xs.iter().copied().fold(f64::MAX, f64::min);
            let right = xs.iter().copied().fold(f64::MIN, f64::max);
            let top = ys.iter().copied().fold(f64::MAX, f64::min);
            let low = ys.iter().copied().fold(f64::MIN, f64::max);
            // Wicks are thinner, axis tags wider and dashes of the last price line flatter
            let wide = right - left > 2.5 * ratio && right - left < 40.0 * ratio;
            let plot = top > LEGEND * ratio && right < (W - AXIS) * ratio;
            if wide && plot && low - top > 1.5 * ratio {
                out.push([left, right - left, top]);
            }
        }
    }
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    out.dedup_by(|a, b| (a[0] - b[0]).abs() < 1.0);
    out
}

/// What one frame did to the bars both frames show: the spread of their steps sideways, the
/// largest step up or down, and the largest change of a body's width.
fn step(before: &[[f64; 3]], after: &[[f64; 3]], moved: f64) -> Option<[f64; 4]> {
    let (mut least, mut most, mut rise, mut width) = (f64::MAX, f64::MIN, 0.0_f64, 0.0_f64);
    for a in after {
        let from = a[0] - moved;
        let near = before
            .iter()
            .min_by(|p, q| (p[0] - from).abs().total_cmp(&(q[0] - from).abs()))?;
        if (near[0] - from).abs() > 3.0 {
            continue;
        }
        least = least.min(a[0] - near[0]);
        most = most.max(a[0] - near[0]);
        rise = rise.max((a[2] - near[2]).abs());
        width = width.max((a[1] - near[1]).abs());
    }
    (most >= least).then_some([most - least, rise, width, (most + least) / 2.0])
}

fn drag(ratio: f64) {
    let mut h = host();
    let mut rng = Rng(7);
    let (mut x, mut now) = (400.0, 0.0);
    h.advance(now);
    // A zoom leaves bars a fractional distance apart, as they are for most of a chart's life
    wheel(&mut h, 0.0, -100.0, now);
    for _ in 0..60 {
        now += FRAME;
        h.advance(now);
    }
    point(&mut h, PRESS, MOUSE, x, 300.0, now);
    x += 20.0;
    point(&mut h, MOVE, MOUSE, x, 300.0, now);
    h.advance(now);
    let mut last = bodies(&mut h, ratio);
    let (mut uneven, mut spread, mut rise, mut width) = (0, 0.0_f64, 0.0_f64, 0.0_f64);
    let mut frames = 0;
    for _ in 0..180 {
        let dx = 2.0 + rng.next() * 8.0;
        now += FRAME;
        x += dx;
        point(&mut h, MOVE, MOUSE, x, 300.0, now);
        h.advance(now);
        let next = bodies(&mut h, ratio);
        if let Some([s, r, w, _]) = step(&last, &next, dx * ratio) {
            frames += 1;
            uneven += usize::from(s > 0.01);
            spread = spread.max(s);
            rise = rise.max(r);
            width = width.max(w);
        }
        last = next;
    }
    println!(
        "drag at {ratio}x: bars moved unevenly on {uneven} of {frames} frames (up to {spread:.2} \
         px), body width changed by up to {width:.2} px, largest jump of the price scale \
         {rise:.1} px in one frame"
    );
}

fn after_release(device: u32, name: &str) {
    let mut h = host();
    let (mut x, mut now) = (300.0, 0.0);
    h.advance(now);
    point(&mut h, PRESS, device, x, 300.0, now);
    for _ in 0..12 {
        now += FRAME;
        x += 16.0;
        point(&mut h, MOVE, device, x, 300.0, now);
        h.advance(now);
    }
    point(&mut h, RELEASE, device, x, 300.0, now);
    let (mut last, mut frames, mut far) = (bodies(&mut h, 2.0), 0, 0.0);
    for k in 1..=240 {
        now += FRAME;
        let moving = h.advance(now) & MOVING != 0;
        let next = bodies(&mut h, 2.0);
        // The step shrinks from the drag's own, so the last one found is the best guess
        let guess = if k == 1 { 32.0 } else { far };
        if let Some([_, _, _, d]) = step(&last, &next, guess) {
            if d.abs() > 0.01 {
                frames = k;
            }
            far = d;
        }
        last = next;
        if !moving {
            break;
        }
    }
    println!("release of a {name} drag at 960 px/s: the chart moves on for {frames} frames");
}

fn zoom(ratio: f64) {
    let mut h = host();
    let mut now = 0.0;
    h.advance(now);
    let spacing = |b: &[[f64; 3]]| (b[b.len() - 1][0] - b[0][0]) / (b.len() - 1) as f64;
    let first = spacing(&bodies(&mut h, ratio));
    wheel(&mut h, 0.0, -100.0, now);
    let (mut last, mut frames, mut most) = (first, 0, 0.0_f64);
    for k in 1..=120 {
        now += FRAME;
        let moving = h.advance(now) & MOVING != 0;
        let next = spacing(&bodies(&mut h, ratio));
        if (next / last - 1.0).abs() > 1e-4 {
            frames = k;
            most = most.max((next / last - 1.0).abs());
        }
        last = next;
        if !moving {
            break;
        }
    }
    println!(
        "one wheel notch: bars grow {:.1} percent over {frames} frames, at most {:.1} percent in \
         one",
        (last / first - 1.0) * 100.0,
        most * 100.0
    );
}

fn main() {
    for ratio in [1.0, 2.0, 2.625] {
        drag(ratio);
    }
    after_release(TOUCH, "touch");
    after_release(MOUSE, "mouse");
    zoom(2.0);
}
