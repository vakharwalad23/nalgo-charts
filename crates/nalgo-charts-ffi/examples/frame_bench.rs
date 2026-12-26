//! Times the chart engine on synthetic bars and ticks: tick ingest, crosshair moves, frame
//! encoding and the whole frame a host runs at every vsync. `cargo run --release -p
//! nalgo-charts-ffi --example frame_bench`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::time::Instant;

use nalgo_charts::Chart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::{Pointer, PointerKind, PointerType};
use nalgo_charts::indicators::IndicatorsChart;
use nalgo_charts::paint::Point;
use nalgo_charts_ffi::{ChartHost, FrameBuffer, Spot};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");
const WARM: usize = 300;
const RUNS: usize = 3_000;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn bars(n: usize, rng: &mut Rng) -> Vec<Bar> {
    let mut close = 24_500.0;
    (0..n)
        .map(|i| {
            let open = close;
            close = open + (rng.next() - 0.5) * 20.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open,
                high: open.max(close) + rng.next() * 6.0,
                low: open.min(close) - rng.next() * 6.0,
                close,
                volume: 1_000.0 + rng.next() * 5_000.0,
            }
        })
        .collect()
}

fn chart(n: usize, w: f64, h: f64, indicators: bool) -> (Chart, i64) {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(w, h);
    c.load(bars(n, &mut rng), true);
    if indicators {
        c.set_indicator("ribbon", RIBBON, "").unwrap();
        c.set_indicator("rsi", RSI, "").unwrap();
    }
    (c, OPEN + (n as i64 - 1) * MIN)
}

fn stats(label: &str, mut v: Vec<f64>) {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    println!(
        "{label:<44} median {:>8.2} us  p99 {:>8.2} us",
        at(0.5),
        at(0.99)
    );
}

fn time(f: impl FnMut(usize)) -> Vec<f64> {
    time_runs(WARM, RUNS, f)
}

fn time_runs(warm: usize, runs: usize, mut f: impl FnMut(usize)) -> Vec<f64> {
    for i in 0..warm {
        f(i);
    }
    (0..runs)
        .map(|i| {
            let t = Instant::now();
            f(i + warm);
            t.elapsed().as_secs_f64() * 1e6
        })
        .collect()
}

fn mouse(x: f64, y: f64) -> Pointer {
    Pointer {
        kind: PointerKind::Move,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    }
}

fn main() {
    // `2000x1600` runs that size alone
    let only = std::env::args().nth(1);
    for &(n, w, h) in &[
        (2_000, 800.0, 500.0),
        (2_000, 1_600.0, 900.0),
        (50_000, 1_600.0, 900.0),
    ] {
        if only.as_ref().is_some_and(|o| *o != format!("{n}x{w}")) {
            continue;
        }
        println!("--- {n} bars, {w} x {h}");
        for indicators in [false, true] {
            let tag = if indicators { "ribbon+rsi" } else { "plain" };
            let (mut c, mut t) = chart(n, w, h, indicators);
            let mut rng = Rng(7);
            stats(
                &format!("tick in forming bar ({tag})"),
                time(|_| {
                    t += 10;
                    c.tick(t, 24_500.0 + rng.next() * 10.0, 1.0);
                }),
            );
            let (mut c, _) = chart(n, w, h, indicators);
            stats(
                &format!("crosshair move ({tag})"),
                time(|i| {
                    c.pointer(mouse((i % 700) as f64 + 20.0, 200.0));
                }),
            );
            let (mut c, _) = chart(n, w, h, indicators);
            c.pointer(mouse(300.0, 200.0));
            let mut fb = FrameBuffer::default();
            stats(
                &format!("render into frame buffer ({tag})"),
                time(|_| {
                    fb.clear();
                    c.render(&mut fb);
                }),
            );
            let words = fb.words.len();
            let (mut c, mut t) = chart(n, w, h, indicators);
            let mut rng = Rng(11);
            stats(
                &format!("full frame: tick+move+render ({tag})"),
                time(|i| {
                    t += 250;
                    c.tick(t, 24_500.0 + rng.next() * 10.0, 1.0);
                    c.pointer(mouse((i % 700) as f64 + 20.0, 200.0));
                    fb.clear();
                    c.render(&mut fb);
                }),
            );
            println!(
                "{:<44} {words} words, {} text bytes",
                "frame size",
                fb.text.len()
            );
            let (c, _) = chart(n, w, h, indicators);
            let mut host = ChartHost::with_chart(c);
            host.render();
            stats(
                &format!("host hover frame: move+render ({tag})"),
                time(|i| {
                    host.pointer(1, 1, 0, Spot::untimed((i % 700) as f64 + 20.0, 200.0));
                    host.render();
                }),
            );
            let (c, t0) = chart(n, w, h, indicators);
            let mut host = ChartHost::with_chart(c);
            let mut t = t0 as f64;
            let mut rng = Rng(17);
            let mut rebuilt = 0;
            let mut live_words = 0;
            stats(
                &format!("host layered frame: tick+move+live ({tag})"),
                time(|i| {
                    t += 250.0;
                    host.tick(t, 24_500.0 + rng.next() * 10.0, 1.0);
                    host.pointer(1, 1, 0, Spot::untimed((i % 700) as f64 + 20.0, 200.0));
                    rebuilt += usize::from(host.render_layers());
                    live_words = host.layer_frame(1).map_or(0, |f| f.words.len());
                }),
            );
            println!(
                "{:<44} base redrawn on {rebuilt} of {} frames, live {live_words} words",
                "layered frames",
                WARM + RUNS
            );
            let (c, t0) = chart(n, w, h, indicators);
            let mut host = ChartHost::with_chart(c);
            let mut t = t0 as f64;
            let mut rng = Rng(13);
            stats(
                &format!("host tick frame: tick+move+render ({tag})"),
                time(|i| {
                    t += 250.0;
                    host.tick(t, 24_500.0 + rng.next() * 10.0, 1.0);
                    host.pointer(1, 1, 0, Spot::untimed((i % 700) as f64 + 20.0, 200.0));
                    host.render();
                }),
            );
            let (c, t0) = chart(n, w, h, indicators);
            let mut host = ChartHost::with_chart(c);
            host.set_mesh(true);
            let mut t = t0 as f64;
            let mut rng = Rng(13);
            let (mut words, mut vertices) = (0, 0);
            stats(
                &format!("host mesh tick frame: tick+move+render ({tag})"),
                time(|i| {
                    t += 250.0;
                    host.tick(t, 24_500.0 + rng.next() * 10.0, 1.0);
                    host.pointer(1, 1, 0, Spot::untimed((i % 700) as f64 + 20.0, 200.0));
                    host.render();
                    words = host.frame().words.len();
                    vertices = host.frame().vertex_count();
                }),
            );
            println!("    mesh frame: {words} words, {vertices} vertices");
        }
        let (mut c, _) = chart(n, w, h, true);
        let rng_bars = bars(n, &mut Rng(3));
        stats(
            "load + run indicators",
            time_runs(20, 200, |_| c.load(rng_bars.clone(), true)),
        );
    }
}
